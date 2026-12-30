//! Run the unmodified Python launchers with the freshly built library.
//! The installer stand-in supplies candidate bytes, never a release checksum.
//! Exercise the unmodified installer separately with failed offline downloads.
use crate::checkout::{Result, file_sha, require, say};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::symlink,
    path::Path,
    process::{Command, ExitCode},
};

const MODULE: &str = "release_diagnostics.abi3.so";

fn platform() -> &'static str {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        ("macos", "aarch64") => "darwin-arm64",
        _ => panic!("unsupported release diagnostics host"),
    }
}

fn record(event: &str) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(env::var_os("CALLS").unwrap())
        .unwrap();
    writeln!(file, "{event}").unwrap();
}

// Only the selected interpreter and this executable are reachable in the test
// process. A wrong command, extra call or changed argument fails the parent.
pub fn mock() -> Option<ExitCode> {
    let mut args = env::args();
    let exe = args.next()?;
    let name = Path::new(&exe).file_name()?.to_str()?;
    if !matches!(name, "sh" | "curl" | "shasum" | "chrono-host-release") {
        return None;
    }
    let args: Vec<_> = args.collect();
    let case = env::var("SCENARIO").unwrap();
    let root = env::current_dir().unwrap();
    let temp = env::temp_dir();
    record(name);
    match name {
        "sh" => {
            assert_eq!(args.len(), 4);
            assert_eq!(
                Path::new(&args[0]),
                root.join(".github/release/diagnostics.sh")
            );
            assert_eq!(Path::new(&args[1]), root);
            assert_eq!(args[2], platform());
            let dir = Path::new(&args[3]);
            assert_eq!(dir.parent(), Some(temp.as_path()));
            let module = dir.join(MODULE);
            assert!(!module.exists());
            if case == "child-format" {
                return Some(ExitCode::from(23));
            }
            if case == "invalid-module" {
                fs::write(module, b"not an extension").unwrap();
            } else {
                fs::copy(env::var_os("CANDIDATE").unwrap(), &module).unwrap();
                assert_eq!(file_sha(&module).ok().unwrap(), env::var("DIGEST").unwrap());
            }
        }
        "curl" => {
            assert_eq!(args.len(), 9);
            assert_eq!(
                &args[..7],
                [
                    "-q",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "-fsSL",
                    "-o"
                ]
            );
            assert_eq!(Path::new(&args[7]), temp.join(MODULE));
            assert_eq!(
                args[8],
                format!(
                    "https://github.com/chrono-harness/chrono-harness-copier/releases/download/v0.1.88/release_diagnostics-{}.abi3.so",
                    platform()
                )
            );
            if case == "missing" {
                return Some(ExitCode::from(22));
            }
            fs::write(&args[7], b"damaged").unwrap();
        }
        "shasum" => {
            assert_eq!(args, ["-a", "256"]);
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, b"damaged");
            let sum = Sha256::digest(bytes);
            for byte in sum {
                print!("{byte:02x}");
            }
            println!("  -");
        }
        "chrono-host-release" => {
            assert_eq!(args.len(), 3);
            assert_eq!(args[0], env::var("COMMAND").unwrap());
            assert_eq!(args[1], "--copier-diagnostic");
            let receipt = Path::new(&args[2]);
            assert_eq!(receipt.parent(), Some(temp.as_path()));
            assert!(fs::read(receipt).unwrap().is_empty());
            io::stdout().write_all(b"plan\xff\n").unwrap();
            io::stderr().write_all(b"first\xfe\n").unwrap();
            match case.as_str() {
                "success" => {
                    fs::write(env::var_os("GITHUB_OUTPUT").unwrap(), b"mode=preview\n").unwrap()
                }
                "exit" => return Some(ExitCode::from(7)),
                "signal" => {
                    let diagnostic = serde_json::json!({
                        "class": "ValueError",
                        "message": "refused",
                        "frames": ["plan.open_output"],
                    });
                    fs::write(receipt, diagnostic.to_string()).unwrap();
                    unsafe extern "C" {
                        fn raise(signal: std::ffi::c_int) -> std::ffi::c_int;
                    }
                    // SAFETY: SIGTERM is 15 on the supported Darwin and Linux targets.
                    // raise targets only this worker. A normal exit would skip status.signal().
                    let result = unsafe { raise(15) };
                    panic!("worker survived SIGTERM, raise returned {result}");
                }
                "malformed" => fs::write(receipt, b"{").unwrap(),
                "unknown-site" | "unknown-class" => {
                    let site = if case == "unknown-site" {
                        "plan.unknown"
                    } else {
                        "plan.call"
                    };
                    let diagnostic = serde_json::json!({
                        "class": "builtins.UnknownReleaseError",
                        "message": "refused",
                        "frames": [site],
                    });
                    fs::write(receipt, diagnostic.to_string()).unwrap();
                    return Some(ExitCode::from(9));
                }
                "key" | "ordinary" | "missing-event" | "json" | "json-accepted" | "child"
                | "child-recorded" | "http" => {
                    let diagnostic = match case.as_str() {
                        "key" | "ordinary" => serde_json::json!({
                            "class": "KeyError",
                            "message": "'GITHUB_REPOSITORY'",
                            "frames": [if case == "key" { "plan.repository" } else { "plan.call" }],
                        }),
                        "missing-event" => serde_json::json!({
                            "class": "FileNotFoundError",
                            "message": "[Errno 2] No such file or directory: 'event.json'",
                            "frames": ["plan.read_event"],
                        }),
                        "json" | "json-accepted" => serde_json::json!({
                            "class": "json.decoder.JSONDecodeError",
                            "message": "recorded",
                            "frames": ["plan.decode_event"],
                            "json_source": if case == "json" { "!" } else { "{}" },
                        }),
                        "child" | "child-recorded" => serde_json::json!({
                            "class": "subprocess.CalledProcessError",
                            "message": "recorded",
                            "frames": ["plan.call", "event.source_config", "config.api", "api.check_output"],
                            "child": (case == "child").then_some((23, ["gh", "api"])),
                        }),
                        _ => serde_json::json!({
                            "class": "urllib.error.HTTPError",
                            "message": "HTTP Error 422: Unprocessable Entity",
                            "frames": ["publish.call", "request.open"],
                        }),
                    };
                    fs::write(receipt, diagnostic.to_string()).unwrap();
                    return Some(ExitCode::from(9));
                }
                "decode" | "frames" | "plan-frame" | "incomplete" => {
                    let diagnostic = match case.as_str() {
                        "decode" => {
                            serde_json::json!({"class":"UnicodeDecodeError","message":"unused",
                            "frames":["plan.read_event"],"undecodable":[65,255]})
                        }
                        "incomplete" => {
                            serde_json::json!({"class":"ValueError","message":"refused"})
                        }
                        "plan-frame" => {
                            serde_json::json!({"class":"ValueError","message":"refused",
                            "frames":["plan.call"]})
                        }
                        _ => serde_json::json!({"class":"ValueError","message":"refused",
                            "frames":["publish.call","main.config","config.require","require.raise"]}),
                    };
                    fs::write(receipt, diagnostic.to_string()).unwrap();
                    return Some(ExitCode::from(9));
                }
                name if name.starts_with("config-") => {
                    let mut class = "ValueError";
                    let mut message = "E_RELEASE_PUBLICATION: fail (os error 2)";
                    let mut frames = vec!["publish.call", "main.config"];
                    match name {
                        "config-workflow" => frames = vec!["plan.call", "event.workflow_config"],
                        "config-receipt" => frames = vec!["plan.call", "event.receipt_config"],
                        "config-source" => frames = vec!["plan.call", "event.source_config"],
                        "config-publish" => {}
                        "config-open" => message = "E_RELEASE_PUBLICATION: fail (os error 2",
                        "config-prefix" => message = "fail (os error 2)",
                        "config-class" => class = "RuntimeError",
                        "config-site" => frames[1] = "main.dist",
                        "config-nested" => frames.push("config.require"),
                        "config-last" => {
                            message = "E_RELEASE_PUBLICATION: (os error 7) (os error 2)"
                        }
                        _ => panic!("unexpected config scenario"),
                    }
                    let value =
                        serde_json::json!({"class":class, "message":message, "frames":frames});
                    fs::write(receipt, value.to_string()).unwrap();
                    return Some(ExitCode::from(9));
                }
                _ => panic!("unexpected business command"),
            }
        }
        _ => unreachable!(),
    }
    Some(ExitCode::SUCCESS)
}

fn ordered(mut output: &str, fragments: &[&str]) -> bool {
    for fragment in fragments {
        let Some((_, rest)) = output.split_once(fragment) else {
            return false;
        };
        output = rest;
    }
    true
}

// Match application frames exactly. CPython supplies its own subprocess line numbers.
fn config_trace(entry: &Path, case: &str, trace: &str) -> bool {
    let publishing = entry.ends_with("publish.py");
    let plan = if publishing {
        entry.canonicalize().unwrap().with_file_name("plan.py")
    } else {
        entry.to_owned()
    };
    let mut frames = trace.lines().filter(|line| line.starts_with("  File "));
    let mut at = |path: &Path, line: usize, name: &str| {
        frames.next()
            == Some(format!("  File \"{}\", line {line}, in {name}", path.display()).as_str())
    };
    let expected = match case {
        "config-open" => Some("ValueError: E_RELEASE_PUBLICATION: fail (os error 2"),
        "config-prefix" => Some("ValueError: fail (os error 2)"),
        "config-class" => Some("RuntimeError: E_RELEASE_PUBLICATION: fail (os error 2)"),
        "config-site" | "config-nested" => {
            Some("ValueError: E_RELEASE_PUBLICATION: fail (os error 2)")
        }
        "config-publish" | "config-last" | "config-workflow" | "config-receipt"
        | "config-source" => None,
        _ => unreachable!(),
    };
    if !trace.starts_with("Traceback (most recent call last):\n") {
        return false;
    }
    if publishing {
        let site = if case == "config-site" { 149 } else { 145 };
        if !at(entry, 224, "<module>")
            || !at(entry, site, "main")
            || (case == "config-nested" && !at(&plan, 32, "config_at"))
        {
            return false;
        }
    } else {
        let line = match case {
            "config-workflow" => 338,
            "config-receipt" => 352,
            "config-source" => 355,
            _ => unreachable!(),
        };
        if !at(entry, 359, "<module>") || !at(entry, line, "event_plan") {
            return false;
        }
    }
    if let Some(recorded) = expected {
        return frames.next().is_none() && trace.ends_with(&format!("\n{recorded}\n"));
    }
    at(&plan, 33, "config_at")
        && at(&plan, 23, "api")
        && ["check_output", "run", "__init__", "_execute_child"]
            .iter()
            .all(|name| {
                frames.next().is_some_and(|line| {
                    line.contains("subprocess.py\", line ")
                        && line.ends_with(&format!(", in {name}"))
                })
            })
        && frames.next().is_none()
        && trace.lines().last().is_some_and(|line| {
            line.starts_with("FileNotFoundError: [Errno 2] ") && line.ends_with(": 'gh'")
        })
}

// Only an explicit third argument selects host sources. Both built-in launchers
// below continue to use the original two-argument API and installer.
fn host_input(case: &str, path: &Path) -> Result<&'static str> {
    use serde_json::json;
    let mut map = json!({
        "lines": {
            "plan": ["", "host_plan()", "raise failure"],
            "publish": ["host_main()", "", "", "host_config()"]
        },
        "sites": {
            "publish.call": ["publish", "launch_host", 1, 1, 0, 11],
            "main.config": ["publish", "read_host", 4, 4, 0, 13],
            "config.require": ["plan", "check_host", 2, 2, 0, 11],
            "require.raise": ["plan", "reject_host", 3, 3, 0, 13]
        }
    });
    let mut receipt = "frames";
    match case {
        "host-publish" => {}
        "host-plan" => {
            map["lines"].as_object_mut().unwrap().remove("publish");
            map["sites"] = json!({"plan.call": ["plan", "start_host", 2, 2, 0, 11]});
            receipt = "plan-frame";
        }
        "host-missing" => {
            map["sites"].as_object_mut().unwrap().remove("main.config");
        }
        "host-zero" => map["sites"]["main.config"][2] = json!(0),
        "host-reversed" => map["sites"]["main.config"][3] = json!(3),
        "host-end" => map["sites"]["main.config"][3] = json!(5),
        "host-script" => {
            map["lines"]["other"] = map["lines"]["publish"].clone();
            map["sites"]["main.config"][0] = json!("other");
        }
        "host-no-lines" => map["lines"] = json!({}),
        "host-no-publisher" => {
            map["lines"].as_object_mut().unwrap().remove("publish");
        }
        "host-bad-source" | "host-bad-receipt" | "host-incomplete" => {
            fs::write(path, b"{")?;
            return Ok(match case {
                "host-bad-receipt" => "malformed",
                "host-incomplete" => "incomplete",
                _ => "frames",
            });
        }
        "host-absent" => return Ok("frames"),
        "host-empty" => return Ok("exit"),
        _ => unreachable!(),
    }
    fs::write(path, serde_json::to_vec(&map)?)?;
    Ok(receipt)
}

fn source_trace(entry: &Path, trace: &str, host: bool) -> bool {
    let plan = entry.canonicalize().unwrap().with_file_name("plan.py");
    let expected = if !host && entry.ends_with("plan.py") {
        vec![(
            entry,
            362,
            "<module>",
            r#"with open(os.environ["GITHUB_OUTPUT"], "a") as output:"#,
        )]
    } else if !host {
        vec![
            (entry, 224, "<module>", "main()"),
            (entry, 145, "main", "config = config_at(repo, sha)"),
            (
                &plan,
                32,
                "config_at",
                r#"require(re.fullmatch(r"[0-9a-f]{40}", sha), "release config requires a commit SHA")"#,
            ),
            (&plan, 19, "require", "raise ValueError(message)"),
        ]
    } else if entry.ends_with("publish.py") {
        vec![
            (entry, 1, "launch_host", "host_main()"),
            (entry, 4, "read_host", "host_config()"),
            (&plan, 2, "check_host", "host_plan()"),
            (&plan, 3, "reject_host", "raise failure"),
        ]
    } else {
        vec![(entry, 2, "start_host", "host_plan()")]
    };
    // CPython can underline an expression if column positions are enabled.
    let mut lines = trace.lines().filter(|line| {
        let text = line.trim();
        text.is_empty() || !text.bytes().all(|byte| matches!(byte, b'~' | b'^'))
    });
    if lines.next() != Some("Traceback (most recent call last):") {
        return false;
    }
    for (file, line, function, excerpt) in expected {
        let header = format!("  File \"{}\", line {line}, in {function}", file.display());
        if lines.next() != Some(header.as_str()) || lines.next().map(str::trim) != Some(excerpt) {
            return false;
        }
    }
    lines.eq(["ValueError: refused"])
}

// Fail the other launcher's installer before it imports the candidate. The
// interpreter formats its own independent command, including any outer quotes.
fn child_exception(root: &Path, bin: &Path) -> Result<String> {
    let run = tempfile::tempdir_in(bin)?;
    let calls = run.path().join("calls");
    let probe = Command::new(env::var_os("COPIER_TEST_PYTHON").unwrap())
        .args(["-I", "-B", "-S"])
        .arg(root.join(".github/release/publish.py"))
        .current_dir(root)
        .env_clear()
        .env("TMPDIR", run.path())
        .env("PATH", bin)
        .env("SCENARIO", "child-format")
        .env("CALLS", &calls)
        .output()?;
    require(probe.status.code() == Some(1) && probe.stdout.is_empty())?;
    require(fs::read(&calls)? == b"sh\n")?;
    let line = std::str::from_utf8(&probe.stderr)
        .ok()
        .and_then(|s| s.lines().last())
        .unwrap_or_default();
    let prefix = "subprocess.CalledProcessError: Command ";
    let suffix = " returned non-zero exit status 23.";
    let (quote, rest) = line
        .strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(suffix))
        .and_then(|s| s.split_once("['sh', "))
        .ok_or_else(|| io::Error::other(format!("unexpected installer exception: {line}")))?;
    require(matches!(quote, "" | "'") && rest.ends_with(&format!("]{quote}")))?;
    Ok(format!("{prefix}{quote}['gh', 'api']{quote}{suffix}"))
}

fn exercise(
    root: &Path,
    bin: &Path,
    candidate: &Path,
    digest: &str,
    script: &str,
    case: &str,
) -> Result<()> {
    let child = (case == "child")
        .then(|| child_exception(root, bin))
        .transpose()?;
    let run = tempfile::tempdir_in(bin)?;
    let temp = run.path();
    let calls = temp.join("calls");
    let output = temp.join("output");
    let install = script == "diagnostics.sh";
    let host = case.starts_with("host-");
    let entry = if host {
        temp.canonicalize()?.join(script)
    } else {
        root.join(".github/release").join(script)
    };
    let command = if script == "plan.py" {
        "plan-template-release"
    } else {
        "publish-template-release"
    };
    let mut scenario = case;
    let mut cmd = if install {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg(&entry).arg(root).arg(platform()).arg(temp);
        cmd
    } else {
        let mut cmd = Command::new(env::var_os("COPIER_TEST_PYTHON").unwrap());
        cmd.args(["-I", "-B", "-S"]).arg(&entry);
        if host {
            let source = temp.join("sources.json");
            scenario = host_input(case, &source)?;
            fs::write(&entry, include_bytes!("../../fixtures/host-diagnostics.py"))?;
            let module = temp.join(MODULE);
            fs::copy(candidate, &module)?;
            require(file_sha(&module)? == digest)?;
            cmd.arg(command).arg(source);
        }
        cmd
    };
    // Keep the installer double available while making the business command
    // absent only for this invocation. Other cases share the original bin.
    let path = if case == "no-worker" {
        symlink(env::current_exe()?, temp.join("sh"))?;
        temp
    } else {
        bin
    };
    let result = cmd
        .current_dir(root)
        .env_clear()
        .env("TMPDIR", temp)
        .env("PATH", path)
        .env("SCENARIO", scenario)
        .env("CALLS", &calls)
        .env("COMMAND", command)
        .env("CANDIDATE", candidate)
        .env("DIGEST", digest)
        .env("GITHUB_OUTPUT", &output)
        .output()?;
    let seen = fs::read_to_string(&calls).unwrap_or_default();
    let stderr = &result.stderr;
    let trace = stderr
        .strip_prefix(b"first\xfe\n")
        .and_then(|s| std::str::from_utf8(s).ok());
    let (code, expected_calls, valid) = match case {
        "missing" => (22, "curl\n", stderr.is_empty()),
        "wrong" => (
            1,
            "curl\nshasum\n",
            stderr
                == format!(
                    "SHA-256 mismatch for release_diagnostics-{}.abi3.so\n",
                    platform()
                )
                .as_bytes(),
        ),
        "invalid-module" => (
            1,
            "sh\n",
            String::from_utf8_lossy(stderr).contains("ImportError"),
        ),
        "success" => (0, "sh\nchrono-host-release\n", trace == Some("")),
        "exit" => (7, "sh\nchrono-host-release\n", trace == Some("")),
        "no-worker" => (
            1,
            "sh\n",
            std::str::from_utf8(stderr).is_ok_and(|s| {
                s.contains("plan.py\", line 16, in <module>")
                    && s.lines()
                        .last()
                        .is_some_and(|line| line.starts_with("FileNotFoundError:"))
            }),
        ),
        "unknown-site" | "unknown-class" => {
            // The first receipt has both faults. Site lookup must fail first.
            let valid = trace.and_then(|s| s.lines().last()).is_some_and(|line| {
                if case == "unknown-site" {
                    line == "ValueError: unknown release frame plan.unknown"
                } else {
                    line.starts_with("AttributeError:")
                        && line.contains("builtins")
                        && line.contains("UnknownReleaseError")
                }
            });
            (1, "sh\nchrono-host-release\n", valid)
        }
        "malformed" => (
            1,
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| s.contains("RuntimeError: EOF")),
        ),
        "json-accepted" => (
            1,
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| {
                s.ends_with("ValueError: the original and current JSON decoders disagree\n")
                    && !s.contains("JSONDecodeError: recorded")
            }),
        ),
        "key" | "ordinary" | "missing-event" | "json" | "child" | "child-recorded" | "http" => (
            9,
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| translated_trace(case, s, child.as_deref())),
        ),
        "decode" => (
            9,
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| {
                ordered(
                    s,
                    &[
                        "Traceback (most recent call last):",
                        "plan.py\", line 359, in <module>",
                        "in read_text",
                        "UnicodeDecodeError: 'utf-8' codec can't decode byte 0xff in position 1",
                    ],
                ) && !s.lines().any(|line| line.ends_with(", in open"))
            }),
        ),
        "frames" | "signal" => (
            if case == "signal" { 143 } else { 9 },
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| {
                s.starts_with("Traceback (most recent call last):\n")
                    && s.ends_with("ValueError: refused\n")
                    && source_trace(&entry, s, false)
            }),
        ),
        name if name.starts_with("config-") => (
            9,
            "sh\nchrono-host-release\n",
            trace.is_some_and(|s| config_trace(&entry, case, s)),
        ),
        "host-plan" | "host-publish" => (
            9,
            "chrono-host-release\n",
            trace.is_some_and(|s| source_trace(&entry, s, true)),
        ),
        "host-empty" => (7, "chrono-host-release\n", trace == Some("")),
        _ if host => {
            let error = match case {
                "host-missing" | "host-zero" | "host-reversed" | "host-end" | "host-script" => {
                    "ValueError: unknown release frame main.config"
                }
                "host-no-lines" => "ValueError: missing diagnostic source plan",
                "host-no-publisher" => "ValueError: missing diagnostic source publish",
                "host-incomplete" => "RuntimeError: missing field `frames`",
                "host-bad-receipt" => "RuntimeError: EOF",
                "host-bad-source" => "ValueError: EOF",
                "host-absent" => "FileNotFoundError:",
                _ => unreachable!(),
            };
            let valid = trace
                .and_then(|s| s.lines().last())
                .is_some_and(|line| match case {
                    "host-bad-receipt" | "host-bad-source" | "host-absent" => {
                        line.starts_with(error)
                    }
                    _ => line == error,
                });
            (1, "chrono-host-release\n", valid)
        }
        _ => unreachable!(),
    };
    let stdout: &[u8] = if expected_calls.contains("chrono-host-release") {
        b"plan\xff\n"
    } else {
        b""
    };
    let output_ok = if case == "success" {
        fs::read(&output).is_ok_and(|v| v == b"mode=preview\n")
    } else {
        !output.exists()
    };
    if !valid
        || !output_ok
        || result.status.code() != Some(code)
        || result.stdout != stdout
        || seen != expected_calls
    {
        return say(&format!(
            "{} {case}: observed {seen:?}, output_ok={output_ok}, {result:?}",
            entry.display()
        ));
    }
    Ok(())
}

fn translated_trace(case: &str, trace: &str, child: Option<&str>) -> bool {
    let (frames, exception): (&[&str], _) = match case {
        "key" | "ordinary" => {
            let lookup = trace.lines().any(|line| line.ends_with(", in __getitem__"));
            if lookup != (case == "key") {
                return false;
            }
            (
                &["plan.py\", line 359, in <module>"],
                "KeyError: 'GITHUB_REPOSITORY'",
            )
        }
        "missing-event" => (
            &[
                "plan.py\", line 359, in <module>",
                ", in read_text\n",
                ", in open\n",
            ],
            "FileNotFoundError: [Errno 2] No such file or directory: 'event.json'",
        ),
        "json" => (
            &[
                "plan.py\", line 359",
                "in loads",
                "in decode",
                "in raw_decode",
            ],
            "json.decoder.JSONDecodeError: Expecting value: line 1 column 1 (char 0)",
        ),
        "child" | "child-recorded" => (
            &["plan.py\", line 23, in api", "in check_output", "in run"],
            if case == "child" {
                child.expect("independent subprocess exception")
            } else {
                "subprocess.CalledProcessError: recorded"
            },
        ),
        "http" => (
            &[
                "publish.py\", line 28, in request",
                "in urlopen",
                "in open",
                "in http_response",
                "in error",
                "in _call_chain",
                "in http_error_default",
            ],
            "urllib.error.HTTPError: HTTP Error 422: Unprocessable Entity",
        ),
        _ => unreachable!(),
    };
    trace.starts_with("Traceback (most recent call last):\n")
        && ordered(trace, frames)
        && trace.lines().last() == Some(exception)
}

pub fn check(root: &Path, stage: &Path) -> Result<()> {
    let host = platform();
    if let Some(selected) = env::var_os("COPIER_DIAGNOSTICS_PLATFORM") {
        require(selected == host)?;
    }
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string("release-diagnostics/Cargo.toml")?)
            .map_err(|e| crate::checkout::Failure::Native(e.into()))?;
    let pyo3 = &manifest["dependencies"]["pyo3"];
    require(pyo3["features"].as_array().is_some_and(|features| {
        features.iter().any(|f| f.as_str() == Some("abi3-py39"))
            && features
                .iter()
                .any(|f| f.as_str() == Some("extension-module"))
    }))?;
    println!("candidate PyO3 {} abi3-py39", pyo3["version"]);
    let target = root.join(".chrono-harness/state/copier-tests");
    let library = target.join("release").join(format!(
        "librelease_diagnostics.{}",
        env::consts::DLL_EXTENSION
    ));
    let digest = file_sha(&library)?;
    let bin = tempfile::tempdir_in(stage)?;
    for command in ["sh", "curl", "shasum", "chrono-host-release"] {
        symlink(env::current_exe()?, bin.path().join(command))?;
    }
    for dir in [root.to_owned(), stage.join("copier"), stage.join("binary")] {
        let dir = dir.canonicalize()?;
        let sample = |script, case| exercise(&dir, bin.path(), &library, &digest, script, case);
        sample("diagnostics.sh", "missing")?;
        sample("diagnostics.sh", "wrong")?;
        for script in ["plan.py", "publish.py"] {
            for case in ["invalid-module", "success", "exit", "malformed"] {
                sample(script, case)?;
            }
        }
        sample("plan.py", "decode")?;
        sample("publish.py", "frames")?;
        for case in ["config-workflow", "config-receipt", "config-source"] {
            sample("plan.py", case)?;
        }
        for case in [
            "config-publish",
            "config-open",
            "config-prefix",
            "config-class",
            "config-site",
            "config-nested",
            "config-last",
        ] {
            sample("publish.py", case)?;
        }
        println!(
            "candidate diagnostics passed: {} plan.py publish.py",
            dir.display()
        );
    }
    // Exercise the separate, explicit source-map interface once per library.
    let custom = |script, case| exercise(root, bin.path(), &library, &digest, script, case);
    for case in [
        "host-publish",
        "host-missing",
        "host-end",
        "host-zero",
        "host-reversed",
        "host-script",
        "host-no-lines",
        "host-no-publisher",
        "host-incomplete",
        "host-bad-receipt",
        "host-bad-source",
        "host-absent",
        "host-empty",
    ] {
        custom("publish.py", case)?;
    }
    custom("plan.py", "host-plan")?;
    println!("candidate host sources passed: plan.py publish.py");
    // All three layouts loaded the same library. Exercise its interpreter adapters once.
    for case in [
        "no-worker",
        "signal",
        "unknown-site",
        "unknown-class",
        "key",
        "ordinary",
        "missing-event",
        "json",
        "json-accepted",
        "child",
        "child-recorded",
    ] {
        custom("plan.py", case)?;
    }
    custom("publish.py", "http")?;
    let upload = target.join(MODULE);
    let bytes = fs::copy(library, &upload)?;
    require(file_sha(&upload)? == digest)?;
    println!(
        "candidate {host} {MODULE} bytes={bytes} sha256={digest} Cargo.lock={}",
        file_sha(&root.join("release-diagnostics/Cargo.lock"))?
    );
    Ok(())
}
