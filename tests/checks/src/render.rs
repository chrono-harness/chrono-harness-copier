//! Validate the files produced by the installed Copier renderer.
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::OsStr,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MANIFEST: &str = ".config/mise/conf.d/chrono-harness.toml";
const SELECTED: &str = ".config/mise/conf.d/selected-chrono-harness.toml";
const INSTALLER: &str = ".chrono-harness/installer";
const ANSWERS: &str = ".chrono-harness/template-answers.yml";
const USAGE: &str = ".chrono-harness/USAGE.md";
const ROADMAP: &str = ".github/workflows/issue-roadmap.yml";
const AUTO_MERGE: &str = ".github/workflows/dependabot-auto-merge.yml";
const DEPENDABOT: &str = ".github/dependabot.yml";
const LANDING: &str = ".github/workflows/check-landed-dependency.yml";
const REQUEST: &str = ".chrono-harness/maintain-checks.json";
const DEFAULT_POLICY: &str = ".chrono-harness/default-retention.json";
const POLICY: &str = ".chrono-harness/retention.json";
const LICENSE: &str = "docs/licenses/trureturing-Apache-2.0.txt";
const FILEMAP: &str = ".chrono-harness/FILEMAP.json";
const CONFIG: &str = ".chrono-harness/config.json";
const PLATFORMS: [(&str, &str); 2] = [
    ("linux-x86_64", "linux-x64"),
    ("macos-aarch64", "macos-arm64"),
];

macro_rules! ensure {
    ($condition:expr) => {
        if !($condition) {
            return Err(format!(
                "render assertion failed at line {}: {}",
                line!(),
                stringify!($condition)
            )
            .into());
        }
    };
}
fn text(root: &Path, p: &str) -> Result<String> {
    Ok(fs::read_to_string(root.join(p))?)
}
fn read(root: &Path, p: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(root.join(p))?)?)
}
fn toml(root: &Path, p: &str) -> Result<Value> {
    let t: toml::Value = toml::from_str(&text(root, p)?)?;
    Ok(serde_json::to_value(t)?)
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(|| "expected a string".into())
}
fn rows(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| "expected an array".into())
}
fn keys(v: &Value) -> Result<BTreeSet<String>> {
    Ok(v.as_object()
        .ok_or("expected an object")?
        .keys()
        .cloned()
        .collect())
}
fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}
fn item<'a>(v: &'a Value, field: &str, s: &str) -> Result<&'a Value> {
    rows(v)?
        .iter()
        .find(|r| r[field] == s)
        .ok_or_else(|| format!("missing {field} {s}").into())
}
fn contains(text: &str, fragments: &[&str]) -> Result<()> {
    for s in fragments {
        if !text.contains(s) {
            return Err(format!("missing {s}").into());
        }
    }
    Ok(())
}
fn files(root: &Path) -> Result<BTreeSet<String>> {
    fn visit(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let path = e.path();
            let ty = e.file_type()?;
            if ty.is_dir() {
                visit(root, &path, out)?
            } else if ty.is_file() || ty.is_symlink() {
                out.insert(
                    path.strip_prefix(root)?
                        .to_str()
                        .ok_or("non-UTF-8 rendered path")?
                        .to_owned(),
                );
            }
        }
        Ok(())
    }
    let mut out = BTreeSet::new();
    visit(root, root, &mut out)?;
    Ok(out)
}
fn installer(samples: &Samples) -> Result<()> {
    let own = Path::new(".");
    let request = read(own, ".chrono-harness/installer/request.json")?;
    let answers: Value = serde_yaml_ng::from_str(&text(own, ANSWERS)?)?;
    let pins = toml(own, MANIFEST)?;
    let commands = |request: &Value, pins: &Value| -> Result<bool> {
        let got = rows(&request["tools"])?
            .iter()
            .map(|r| string(&r["command"]))
            .collect::<Result<Vec<_>>>()?;
        let desired: Vec<_> = keys(pins)?
            .into_iter()
            .filter(|name| name.starts_with("http:chrono-"))
            .map(|k| k["http:".len()..].to_owned())
            .collect();
        let actual = got
            .iter()
            .map(|name| name.as_bytes().to_owned())
            .collect::<Vec<_>>();
        let expected = desired
            .iter()
            .map(|name| name.as_bytes().to_owned())
            .collect::<Vec<_>>();
        Ok(crate::policy::command_list_matches(&actual, &expected))
    };
    ensure!(
        request["selection"] == "receipt"
            && request["bind_receipt_inputs"] == true
            && request["bind_registered"] == true
            && commands(&request, &pins["tools"])?
            && answers["tool_install_channels"] == "stable"
            && answers["tool_versions"] == json!({})
            && rows(&request["tools"])?
                .iter()
                .all(|tool| tool["selector"] == "stable")
    );
    // The development host retains its explicit pre-skills selection.
    let selected = toml(own, SELECTED)?;
    ensure!(commands(&request, &selected["tools"])?);
    ensure!(selected == toml(&samples.host("without-skills"), SELECTED)?);
    ensure!(commands(
        &read(&samples.host("default"), ".chrono-harness/installer/request.json")?,
        &toml(&samples.host("default"), SELECTED)?["tools"]
    )?);
    let fetch = fs::read(own.join(INSTALLER).join("fetch.sh"))?;
    for name in [
        "default",
        "without-skills",
        "skills",
        "upgraded",
        "rust-contracts",
        "selected",
        "diagnostics",
        "host-bootstrap",
        "host-release",
        "inputs",
        "judge-routes",
        "judge-cost",
        "worktree",
        "judge-filemap",
        "judge-mixed",
        "judge-projects",
        "judge-ci",
        "judge-workflow",
        "test-git",
        "install-channels",
    ] {
        let host = samples.host(name);
        let pins = toml(&host, MANIFEST)?;
        let r = read(&host, ".chrono-harness/installer/request.json")?;
        let pinned = matches!(name, "upgraded" | "rust-contracts");
        let channel = if pinned { "pinned" } else { "stable" };
        let saved: Value = serde_yaml_ng::from_str(&text(&host, ANSWERS)?)?;
        ensure!(saved["tool_install_channels"] == channel);
        ensure!(files(&host.join(INSTALLER))? == set(&["fetch.sh", "request.json"]));
        ensure!(fs::read(host.join(INSTALLER).join("fetch.sh"))? == fetch);
        ensure!(
            r["selection"] == "receipt"
                && r["bind_receipt_inputs"] == true
                && r["bind_registered"] == host.join(CONFIG).is_file()
                && r["resolver"] == request["resolver"]
                && commands(&r, &pins["tools"])?
        );
        for tool in rows(&r["tools"])? {
            let command = string(&tool["command"])?;
            let repo = string(&tool["repository"])?;
            let pin = &pins["tools"][format!("http:{command}")];
            let version = string(&pin["version"])?;
            for (platform, suffix) in [("linux-x64", "linux-x86_64"), ("macos-arm64", "macos-aarch64")] {
                let artifact = &pin["platforms"][platform];
                ensure!(artifact["url"] == format!(
                    "https://github.com/{repo}/releases/download/v{version}/{command}-{suffix}"
                ));
                let digest = string(&artifact["checksum"])?
                    .strip_prefix("sha256:").ok_or("missing installer checksum")?;
                ensure!(digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()));
                if command == "chrono-host-bootstrap" && host.join(CONFIG).is_file() {
                    let script = text(&host, ".chrono-harness/ci/launch-hosted.sh")?;
                    ensure!(script.contains(&format!("platform={suffix} digest={digest} ;;")));
                    ensure!(script.contains(&format!(
                        r#"run_release_tool host-bootstrap v{version} "chrono-host-bootstrap-$platform" "$digest" "$@""#
                    )));
                }
            }
            let selector = match (name, command) {
                ("install-channels", "chrono-test-git") => "v1.2.3",
                ("install-channels", "chrono-test-git-profile") => "preview",
                (_, "chrono-harness" | "chrono-judge-registration") if pinned => "preview",
                (_, "chrono-pr") if pinned => "stable",
                _ => channel,
            };
            ensure!(tool["selector"] == selector);
        }
        ensure!(
            fs::read(host.join(".chrono-harness/install-tools.sh"))?
                == fs::read(".chrono-harness/install-tools.sh")?
        );
    }
    for name in ["empty", "empty-custom-check"] {
        ensure!(!samples.host(name).join(INSTALLER).exists());
    }
    ensure!(
        text(
            &samples.host("empty-custom-check"),
            ".chrono-harness/install-tools.sh"
        )? == "#!/bin/sh\nexec mise install\n"
    );
    Ok(())
}
fn languages_and_workflows(samples: &Samples) -> Result<()> {
    let full = samples.host("default");
    let chinese = samples.host("chinese");
    let empty = samples.host("empty");
    let selected = samples.host("selected");
    for (name, branches, runner, title) in [
        (
            "default",
            json!(["dev", "main", "integration/**"]),
            "ubuntu-24.04",
            "check",
        ),
        (
            "strict",
            json!(["main", "integration/**"]),
            "macos-15",
            "Host check",
        ),
    ] {
        let host = samples.host(name);
        let ci = read(&host, ".chrono-harness/ci/github.json")?;
        let list = &ci["collection"];
        ensure!(
            list["push_branches"] == branches
                && list["pull_request_branches"] == branches
                && list["branch_creation_base_ref"] == ":default"
                && list["name"] == title
        );
        ensure!(
            list["runs_on"] == runner
                && ci["units"]["setup"]["runs_on"] == runner
                && ci["job_gating"]["detector"]["runs_on"] == runner
        );
        ensure!(host.join(string(&ci["standalone_profile"])?).is_file());
    }
    for (name, expected) in [
        ("default", json!(["dev", "main", "integration/**"])),
        ("strict", json!(["main", "integration/**"])),
        (
            "empty-custom-check",
            json!(["dev", "main", "integration/**"]),
        ),
    ] {
        let host = samples.host(name);
        let workflow: Value =
            serde_yaml_ng::from_str(&text(&host, ".github/workflows/harness-check.yml")?)?;
        for event in ["push", "pull_request"] {
            ensure!(workflow["on"][event]["branches"] == expected);
        }
    }
    for (host, language, label) in [
        (&full, "en", "Refresh the root guide"),
        (&chinese, "zh-CN", "刷新根指南"),
    ] {
        ensure!(text(host, ANSWERS)?.contains(&format!("language: {language}")));
        ensure!(
            toml(host, MANIFEST)?["env"]["CHRONO_INSTRUCTIONS_LOCALE"] == language
                && text(host, USAGE)?.contains(label)
        );
    }
    ensure!(
        fs::read(full.join(ROADMAP))? == fs::read(ROADMAP)?
            && text(&full, ROADMAP)?.contains("CHRONO_ROADMAP_LANGUAGE: en")
            && !empty.join(ROADMAP).exists()
            && text(&chinese, ROADMAP)?
                == text(&full, ROADMAP)?.replace("env:\n  CHRONO_ROADMAP_LANGUAGE: en\n", "")
    );
    for (host, sibling, label) in [
        (&full, "USAGE.zh-CN.md", "刷新根指南"),
        (&chinese, "USAGE.en.md", "Refresh the root guide"),
    ] {
        let alternate = text(host, &format!(".chrono-harness/{sibling}"))?;
        ensure!(
            text(host, USAGE)?.contains(sibling)
                && alternate.contains(label)
                && alternate.contains("](USAGE.md)")
        );
    }
    let mut templates = vec![
        PathBuf::from(".github/PULL_REQUEST_TEMPLATE.md"),
        PathBuf::from(".github/PULL_REQUEST_TEMPLATE.zh-CN.md"),
    ];
    for entry in fs::read_dir(".github/ISSUE_TEMPLATE")? {
        let path = entry?.path();
        if path.extension() == Some(OsStr::new("yml")) {
            templates.push(path);
        }
    }
    for path in templates {
        let ext = path.extension().unwrap().to_str().unwrap();
        let alternate = if path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .ends_with(".zh-CN")
        {
            path.with_extension("").with_extension(ext)
        } else {
            path.with_extension(format!("en.{ext}"))
        };
        let source = fs::read_to_string(&path)?;
        let name = path.file_name().unwrap().to_str().unwrap();
        let localized = if name.contains(".zh-CN.") {
            source.replace(&name.replace(".zh-CN.", "."), &name.replace(".zh-CN.", ".en."))
        } else {
            source.replace(&name.replace(&format!(".{ext}"), &format!(".zh-CN.{ext}")), name)
        };
        ensure!(
            fs::read_to_string(full.join(&path))? == source
                && fs::read_to_string(chinese.join(alternate))? == localized
                && !empty.join(&path).exists()
        );
    }
    ensure!(
        !empty.join(DEPENDABOT).exists()
            && !empty.join(AUTO_MERGE).exists()
            && full.join(AUTO_MERGE).is_file()
    );
    contains(
        &text(&full, DEPENDABOT)?,
        &[
            "package-ecosystem: github-actions",
            "interval: daily",
            "chrono-harness/*",
        ],
    )?;
    ensure!(!text(&full, ANSWERS)?.contains("release_verifier_workflow:"));
    let manual = samples.host("expiring-checks");
    ensure!(
        fs::read(manual.join(DEPENDABOT))? == fs::read(selected.join(DEPENDABOT))?
            && !manual.join(AUTO_MERGE).exists()
    );
    ensure!(fs::read_to_string(selected.join(".github/landed_report.py"))?
        .contains(r#""landed-report-python-trace", "copier", __file__"#));
    for p in [LANDING, ".github/landed_report.py"] {
        ensure!(selected.join(p).is_file() && !full.join(p).exists());
    }
    ensure!(
        fs::read(selected.join(".github/landed_dependency.py"))?
            == fs::read(".github/landed_dependency.py")?
            && !manual.join(LANDING).exists()
    );
    contains(
        &text(&selected, DEPENDABOT)?,
        &[
            "package-ecosystem: cargo",
            "/crates/a",
            "/crates/b",
            "groups:",
            "interval: daily",
            "package-ecosystem: github-actions",
            "target-branch: release",
            "target-branch: dev",
        ],
    )?;
    ensure!(text(&selected, AUTO_MERGE)?.contains(r#"branches: ["dev"]"#));
    let host = samples.host("local-check-retention");
    let d = text(&host, DEPENDABOT)?;
    ensure!(!d.contains("target-branch: dev") && d.contains("target-branch: release"));
    let merge = text(&host, AUTO_MERGE)?;
    contains(
        &merge,
        &[
            "github.event.pull_request.base.ref == github.event.repository.default_branch",
            "pull_request:",
            "github.event.pull_request.user.login == 'dependabot[bot]'",
            "github.event.pull_request.head.repo.full_name == github.repository",
            "!github.event.pull_request.head.repo.fork",
            "!github.event.pull_request.draft",
            "contents: write",
            "pull-requests: write",
            "github.event.pull_request.head.sha",
            "github.event.pull_request.node_id",
            "gh api graphql",
            "enablePullRequestAutoMerge(input:",
            "pullRequestId: $pr, expectedHeadOid: $head, mergeMethod: MERGE",
            "pullRequest { id headRefOid }",
            r#"-f pr="$PR_ID" -f head="$HEAD_SHA""#,
        ],
    )?;
    ensure!(
        !merge.contains("gh pr merge")
            && !merge.contains("autoMergeRequest")
            && !merge.contains("branches:")
            && !merge.contains("uses:")
            && merge.matches("run:").count() == 1
    );
    Ok(())
}

// The checked deployment invokes the fixture through symlinks in an otherwise empty PATH.
pub fn timer_mock() -> Option<ExitCode> {
    let invoked = env::args_os().next()?;
    let name = Path::new(&invoked).file_name()?.to_str()?;
    let (expected, variable) = match name {
        "chrono-host-bootstrap" => ("native-scratch maintain 45".to_owned(), "NATIVE_STATUS"),
        "chrono-harness" => (
            format!("retention --host-root . --request {REQUEST}"),
            "REPORT_STATUS",
        ),
        _ => return None,
    };
    if env::args().skip(1).collect::<Vec<_>>().join(" ") != expected {
        return Some(ExitCode::from(98));
    }
    println!("{name}");
    Some(ExitCode::from(
        env::var(variable)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
    ))
}
fn retention(samples: &Samples) -> Result<()> {
    for name in ["empty", "default", "selected"] {
        for path in [
            POLICY,
            DEFAULT_POLICY,
            REQUEST,
            ".chrono-harness/retention-setup/mise.toml",
        ] {
            ensure!(!samples.host(name).join(path).exists());
        }
    }
    let host = samples.host("local-check-retention");
    let combined = samples.host("expiring-checks");
    let config = toml(&host, MANIFEST)?;
    let command = toml(&combined, MANIFEST)?;
    ensure!(keys(&config["tools"])? == set(&["http:chrono-harness"]));
    ensure!(
        config["tasks"]["harness-maintain-checks"]["run"]
            == format!("chrono-harness retention --host-root . --request {REQUEST}")
    );
    ensure!(read(&host, REQUEST)? == json!({"operation":"maintain"}));
    ensure!(
        read(&combined, REQUEST)?
            == json!({"operation":"maintain","expire_local_check_slots":[".chrono-harness/state/collection/check.json",".chrono-harness/state/other/a b.json"]})
    );
    ensure!(
        keys(&command["tools"])? == set(&["http:chrono-host-bootstrap", "http:chrono-harness"])
    );
    let tmp = tempfile::tempdir()?;
    let exe = env::current_exe()?;
    for tool in ["chrono-harness", "chrono-host-bootstrap"] {
        symlink(&exe, tmp.path().join(tool))?;
    }
    for (native, report, expected) in [(0, 0, 0), (7, 0, 7), (0, 9, 9), (7, 9, 9)] {
        let proved = crate::policy::maintain_exit(native, report);
        ensure!(i32::from(proved) == expected);
        let output = Command::new("/bin/sh")
            .arg("-ec")
            .arg(string(&command["tasks"]["harness-maintain-checks"]["run"])?)
            .env("PATH", tmp.path())
            .env("NATIVE_STATUS", native.to_string())
            .env("REPORT_STATUS", report.to_string())
            .output()?;
        ensure!(
            output.status.code() == Some(expected)
                && output.stdout == b"chrono-harness\n"
                && output.stderr == b"chrono-host-bootstrap\n"
        );
    }
    ensure!(!host.join(POLICY).exists());
    let policy = read(&host, DEFAULT_POLICY)?;
    ensure!(
        policy["max_lifetime_seconds"] == 86400
            && policy["producers"]["check-original"] == json!([".chrono-harness/state/"])
    );
    let setup = toml(&host, ".chrono-harness/retention-setup/mise.toml")?;
    let mut expected_setup = config["tools"]["http:chrono-harness"].clone();
    expected_setup["bin"] = json!("chrono-retention-setup");
    ensure!(setup["tools"]["http:chrono-retention-setup"] == expected_setup);
    ensure!(
        keys(&setup["tools"])? == set(&["http:chrono-retention-setup"])
            && keys(&setup["tools"]["http:chrono-retention-setup"]["platforms"])?
                == set(&["linux-x64", "macos-arm64"])
    );
    ensure!(
        config["tasks"]["harness-setup"]["run"]
            == json!([
                "sh .chrono-harness/install-tools.sh",
                format!(
                    "mise -C .chrono-harness/retention-setup exec http:chrono-retention-setup -- chrono-retention-setup retention --host-root ../.. --install-default {DEFAULT_POLICY}"
                )
            ])
    );
    let host = samples.host("retained-release");
    let mut paths = files(&host)?;
    paths.insert(POLICY.to_owned());
    let registered = read(&host, FILEMAP)?;
    let declared = rows(&registered["files"])?
        .iter()
        .map(|r| string(&r["path"]).map(str::to_owned))
        .collect::<Result<BTreeSet<_>>>()?;
    ensure!(
        paths == declared
            && !host.join(POLICY).exists()
            && !samples.host("empty").join(MANIFEST).exists()
    );
    let selected = samples.host("selected");
    let config = toml(&selected, MANIFEST)?;
    ensure!(
        keys(&config["tools"])? == set(&["http:chrono-pr"])
            && read(&selected, ".chrono-harness/pr.json")?["base"] == "dev"
            && selected
                .join(".github/workflows/harness-check.yml")
                .is_file()
            && config["tasks"]["harness-check"]["run"] == "python3 check.py"
    );
    let host = samples.host("component-ci");
    let workflow = text(&host, ".github/workflows/harness-check.yml")?;
    contains(
        &workflow,
        &[
            "uses: chrono-harness/chrono-harness-instructions@478a7567952feec2842d321b13beeb08ecdb8d3a",
            "uses: chrono-harness/chrono-harness-ci@b3f18c1e5c815e317e5dd85676b550d76eb9e19f",
        ],
    )?;
    ensure!(!workflow.contains("uses: chrono-harness/chrono-harness-pr@"));
    let tools = workflow
        .lines()
        .find(|line| line.contains("ACTION_TOOLS:"))
        .ok_or("missing action tools")?
        .trim()
        .split_once(": ")
        .ok_or("invalid action tools")?
        .1
        .trim_matches('\'');
    let names: BTreeSet<String> = serde_json::from_str(tools)?;
    ensure!(names == set(&["http:chrono-ci", "http:chrono-instructions"]));
    ensure!(
        workflow
            .find(r#">> "$GITHUB_ENV""#)
            .ok_or("missing environment append")?
            < workflow
                .find("install-tools.sh")
                .ok_or("missing install step")?
    );
    let updates = text(&host, DEPENDABOT)?;
    contains(
        &updates,
        &[
            "chrono-ci:\n        patterns:\n        - chrono-harness/chrono-harness-ci",
            "chrono-instructions:\n        patterns:\n        - chrono-harness/chrono-harness-instructions",
        ],
    )?;
    ensure!(!updates.contains("chrono-pr:"));
    Ok(())
}
fn contracts(samples: &Samples) -> Result<()> {
    const OP: &str = "validate.rust-contracts";
    const COMMAND: &str = "chrono-judge-registration";
    for (name, enabled) in [("without-skills", false), ("default", true), ("rust-contracts", true)] {
        let host = samples.host(name);
        let project = read(&host, ".chrono-harness/projects.json")?;
        let actions = &project["scripts"][1]["actions"];
        let inventory = read(&host, FILEMAP)?;
        let plan = &inventory["execution_plans"]["test:host-installation"]["operations"];
        ensure!(
            rows(plan)?.contains(&json!(OP)) == enabled
                && actions.get("rust-contracts").is_some() == enabled
        );
        if enabled {
            ensure!(
                actions["rust-contracts"]
                    == json!({"operation":OP,"tool":COMMAND,"argv":["rust-contracts",CONFIG]})
            );
            let manifest = toml(&host, MANIFEST)?;
            let pin = &manifest["tools"]["http:chrono-judge-registration"];
            let parts = string(&pin["version"])?.split('.').collect::<Vec<_>>();
            ensure!(
                parts.len() == 3
                    && parts
                        .iter()
                        .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            );
            let runner = &manifest["tools"]["http:chrono-harness"];
            let version = semver::Version::parse(string(&runner["version"])?)?;
            ensure!(version >= semver::Version::new(0, 1, 35));
            let entry = read(&host, CONFIG)?;
            for (platform, mise) in PLATFORMS {
                let profile = read(&host, string(&entry["platforms"][platform])?)?;
                for recipe in [runner, pin] {
                    let checksum = string(&recipe["platforms"][mise]["checksum"])?;
                    ensure!(
                        checksum.strip_prefix("sha256:").is_some_and(
                            |s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
                        )
                    );
                }
                let registry = read(&host, string(&profile["registries"]["judges"])?)?;
                let judge = item(&registry["judges"], "id", "registration")?;
                let artifact = item(&profile["environment"]["inputs"], "id", COMMAND)?;
                ensure!(
                    judge["executable"] == artifact["location"]
                        && artifact["presence"] == "present"
                );
                admission(&profile, &registry)?;
                let binding = item(
                    &profile["input_closure"]["bindings"],
                    "id",
                    "verify-host-installation",
                )?;
                ensure!(
                    rows(&binding["inputs"])?.contains(&json!("input:chrono-judge-registration"))
                );
            }
            let source = item(&inventory["files"], "path", ".chrono-harness/ci/setup_sequence.rs")?;
            let proof = &project["scripts"][0]["actions"]["verify-adapters"];
            ensure!(
                source["owner"] == "installer"
                    && source["surface"] == "product"
                    && source["verification"]["roots"][0]["operation"] == proof["operation"]
                    && proof["tool"] == "verus"
                    && rows(plan)?.contains(&proof["operation"])
            );
            let adapter = item(
                &inventory["files"],
                "path",
                ".chrono-harness/ci/host_adapters.rs",
            )?;
            ensure!(
                adapter["owner"] == "host-installation"
                    && adapter["surface"] == "test"
                    && adapter["verification"]["roots"][0]["operation"] == "verify.host-adapters"
            );
        }
        ensure!(text(&host, "AGENTS.md")?.contains("#rust-contracts") == enabled);
    }
    let host = samples.host("custom-rust-contracts");
    let tools = toml(&host, MANIFEST)?;
    ensure!(
        tools["tools"]
            .get("http:chrono-judge-registration")
            .is_some()
            && tools["tools"].get("http:verus").is_some()
            && !host.join(".github/workflows/harness-check.yml").exists()
    );
    ensure!(
        text(&host, USAGE)?
            .contains(r#"["rust-contracts", ".chrono-harness/config.json", "UNIT"]"#)
    );
    Ok(())
}
fn guides(samples: &Samples) -> Result<()> {
    for name in ["empty", "selected", "default"] {
        let host = samples.host(name);
        let guide = text(&host, "AGENTS.md")?;
        ensure!(
            fs::read_link(host.join("AGENTS.md"))? == Path::new("CLAUDE.md")
                && host.join("CLAUDE.md").is_file()
                && text(&host, "CLAUDE.md")? == guide
        );
        contains(
            &guide,
            &[
                "https://github.com/chrono-harness/chrono-harness-main",
                ".chrono-harness/USAGE.md",
            ],
        )?;
        if name == "default" {
            ensure!(read(&host, ".chrono-harness/rules.json")? == json!({"mode":"all"}));
            contains(&guide, &["## job.wait", "## artifact.cleanup"])?;
            for (sample, filename) in [
                ("chinese", "published-rules.json"),
                ("default", "published-rules.en.json"),
            ] {
                let feed = read(Path::new(".chrono-harness"), filename)?;
                let mut expected = string(&feed["notice"])?.to_owned();
                expected.push('\n');
                for r in rows(&feed["rules"])? {
                    expected.push_str(&format!(
                        "\n## {}\n\n{}\n",
                        string(&r["id"])?,
                        string(&r["text"])?
                    ));
                }
                let rendered = text(&samples.host(sample), "CLAUDE.md")?;
                let block = rendered
                    .split_once("<!-- chrono-instructions:begin -->")
                    .ok_or("missing rule start")?
                    .1
                    .split_once("<!-- chrono-instructions:end -->")
                    .ok_or("missing rule end")?
                    .0
                    .trim();
                ensure!(block == expected.trim());
            }
            ensure!(
                !host.join(".chrono-harness/published-rules.json").exists()
                    && !text(&host, ANSWERS)?.contains("published_instruction_feeds")
                    && host.join(LICENSE).is_file()
            );
        } else {
            ensure!(
                !host.join(".chrono-harness/rules.json").exists()
                    && !guide.contains("## job.wait")
                    && !host.join(LICENSE).exists()
            );
        }
        ensure!(!host.join(".chrono-harness/instructions").exists());
        let usage = text(&host, USAGE)?;
        ensure!(usage.contains("Refresh the root guide") == (name == "default"));
    }
    for name in ["empty", "selected", "default", "chinese"] {
        let usage = text(&samples.host(name), USAGE)?;
        ensure!(
            usage.contains("chrono-pr pr-status --pr NUMBER --head-sha SHA") == (name != "empty")
        );
        ensure!(!usage.contains("chrono-pr pr-reminders"));
    }
    let checks = read(
        &samples.host("default"),
        ".chrono-harness/ci/installation-checks.json",
    )?;
    let pr = item(&checks["commands"], "program", "chrono-pr")?;
    ensure!(pr["args"] == json!(["--help"]) && pr["discard_stdout"] == true);
    Ok(())
}

fn admission(profile: &Value, registry: &Value) -> Result<()> {
    ensure!(
        profile["schema_version"] == 5
            && profile["runner"] == json!({"path":".chrono-harness/bin/chrono-harness"})
    );
    ensure!(registry["schema_version"] == 2);
    for judge in rows(&registry["judges"])? {
        ensure!(keys(judge)? == set(&["id", "executable", "argv", "selector", "modes", "after"]));
    }
    for input in rows(&profile["environment"]["inputs"])? {
        ensure!(keys(input)? == set(&["id", "location", "presence"]));
    }
    for tool in rows(&profile["tools"])? {
        ensure!(keys(tool)?.is_subset(&set(&[
            "id",
            "program",
            "resolution",
            "version_argv",
            "version_requirements"
        ])));
    }
    Ok(())
}

fn platform_registry(host: &Path, manifest: &Value) -> Result<()> {
    let entry = read(host, CONFIG)?;
    let worktree = read(host, ".chrono-harness/worktree.json")?;
    ensure!(
        entry["schema"] == "chrono-git-configs/v1" && worktree["git"] == json!({"program":"git"})
    );
    let roles = &worktree["check_inputs"]["roles"];
    ensure!(roles["integration"] == "integration");
    ensure!(roles["feature"] == "delivery");
    ensure!(keys(&entry["platforms"])? == set(&["linux-x86_64", "macos-aarch64"]));
    let mut last = Value::Null;
    for (platform, mise) in PLATFORMS {
        let path = string(&entry["platforms"][platform])?;
        let profile = read(host, path)?;
        let registry = read(host, string(&profile["registries"]["judges"])?)?;
        let judges = rows(&registry["judges"])?;
        ensure!(registry["migration_validator"] == "workflow");
        let policy = read(host, string(&profile["registries"]["workflow"])?)?;
        let migrations = rows(&policy["migrations"])?;
        for (from, to) in [(4, 5), (1, 2)] {
            let mut matches = migrations
                .iter()
                .filter(|m| m["from_version"] == from && m["to_version"] == to);
            let migration = matches.next().ok_or("missing schema transition")?;
            ensure!(matches.next().is_none() && migration["mappings"] == json!([]));
        }
        let workflow = item(&registry["judges"], "id", "workflow")?;
        for id in ["routes", "projects"] {
            ensure!(rows(&workflow["after"])?.contains(&json!(id)));
        }
        let got = judges
            .iter()
            .map(|j| string(&j["id"]).map(str::to_owned))
            .collect::<Result<BTreeSet<_>>>()?;
        ensure!(
            got == set(&[
                "registration",
                "filemap",
                "projects",
                "routes",
                "cost",
                "mixed",
                "workflow"
            ])
        );
        let inventory = read(
            host,
            string(&profile["canonical_check"]["initial_profile"])?,
        )?;
        let p = &inventory["policy"];
        ensure!(
            p["units"].as_array().is_some_and(|u| !u.is_empty())
                || p["units"].as_object().is_some_and(|u| !u.is_empty())
        );
        ensure!(p["registration_config"] == CONFIG && p["facts_config"] == CONFIG);
        admission(&profile, &registry)?;
        for (parent, key) in [
            ("/runner", "sha256"),
            ("/tools/0", "expected_version"),
            ("/environment/inputs/0", "length"),
        ] {
            let mut invalid = profile.clone();
            invalid
                .pointer_mut(parent)
                .ok_or("missing admission input")?[key] = Value::Null;
            ensure!(admission(&invalid, &registry).is_err());
        }
        let mut invalid = registry.clone();
        invalid["judges"][0]["version"] = json!("1.2.3");
        ensure!(admission(&profile, &invalid).is_err());
        for exe in judges
            .iter()
            .map(|j| &j["executable"])
            .chain(std::iter::once(&profile["runner"]["path"]))
        {
            let basename = Path::new(string(exe)?)
                .file_name()
                .and_then(OsStr::to_str)
                .ok_or("no program basename")?;
            let checksum =
                string(&manifest[format!("http:{basename}")]["platforms"][mise]["checksum"])?;
            ensure!(
                checksum
                    .strip_prefix("sha256:")
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            );
        }
        last = read(host, string(&profile["registries"]["filemap"])?)?;
        let configs = rows(&last["configuration_edges"]["configurations"])?
            .iter()
            .filter(|r| r["config"] == path)
            .collect::<Vec<_>>();
        ensure!(configs.len() == 1);
        let mut required = BTreeSet::new();
        for b in rows(&profile["input_closure"]["bindings"])? {
            for source in rows(&b["inputs"])? {
                required.insert((
                    string(source)?.to_owned(),
                    string(&b["consumer"])?.to_owned(),
                    "runtime-input".to_owned(),
                ));
            }
        }
        let mut actual = rows(&configs[0]["edges"])?
            .iter()
            .map(|e| {
                Ok((
                    string(&e["from"])?.to_owned(),
                    string(&e["to"])?.to_owned(),
                    string(&e["kind"])?.to_owned(),
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        actual.sort();
        ensure!(actual == required.into_iter().collect::<Vec<_>>());
    }
    let registered = rows(&last["files"])?
        .iter()
        .map(|r| Ok((string(&r["path"])?.to_owned(), r)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    ensure!(
        registered.keys().cloned().collect::<BTreeSet<_>>() == files(host)?
            && registered["AGENTS.md"]["symlink"] == "CLAUDE.md"
    );
    let roles = registered
        .values()
        .map(|r| string(&r["verification"]["role"]).map(str::to_owned))
        .collect::<Result<BTreeSet<_>>>()?;
    ensure!(roles == set(&["data", "program"]));
    Ok(())
}
fn tools(samples: &Samples) -> Result<()> {
    let full = samples.host("default");
    let selected = samples.host("selected");
    for host in [&full, &samples.host("retained-release")] {
        let registry = read(host, FILEMAP)?;
        let timer = item(
            &registry["files"],
            "path",
            ".chrono-harness/setup-maintenance.sh",
        )?;
        ensure!(
            timer["verification"] == json!({
                "role": "program",
                "roots": [{"path": ".chrono-harness/ci/host_adapters.rs", "operation": "verify.host-adapters"}]
            })
        );
    }
    let config = toml(&full, MANIFEST)?;
    let tools = &config["tools"];
    platform_registry(&full, tools)?;
    ensure!(!selected.join(CONFIG).exists());
    ensure!(
        config["tasks"]["harness-setup"]["run"]
            == json!([
                "sh .chrono-harness/install-tools.sh",
                "mise exec -- chrono-instructions sync-rules --host-root .",
                "sh .chrono-harness/setup-maintenance.sh"
            ])
    );
    let worktree = read(&full, ".chrono-harness/worktree.json")?;
    ensure!(worktree["automatic_cleanup"] == ".chrono-harness/cleanup.json");
    let cleanup = read(&full, ".chrono-harness/cleanup.json")?;
    ensure!(
        cleanup["age_policy"]
            == json!({
                "idle_after_seconds":21600, "preserved_branch_prefix":"retained/"
            })
    );
    ensure!(cleanup["remove_branch"] == false && cleanup["retained_ref"] == "refs/heads/dev");
    ensure!(cleanup.get("retained_producers").is_none());
    let opted = samples.host("operation-directories");
    let directory = ".chrono-harness/state/operation-runs/";
    let mut expected = cleanup.clone();
    expected["artifacts"].as_array_mut().unwrap().push(json!({
        "path": directory, "disposition": "evidence-retain"
    }));
    expected["retained_producers"] = json!([{
        "id": "operation-runs", "directory": directory, "temporary": true,
        "generated_outputs": [], "operations": ["audit.download", "audit.compare"],
        "rolling_directory": {
            "success_keep_seconds": 21600, "failure_keep_seconds": 86400,
            "interrupted_keep_seconds": 86400, "metadata_keep_seconds": 86400
        }
    }]);
    ensure!(read(&opted, ".chrono-harness/cleanup.json")? == expected);
    for (platform, _) in PLATFORMS {
        let path = format!(".chrono-harness/config-{platform}.json");
        let mut profile = read(&full, &path)?;
        ensure!(!rows(&profile["artifacts"])?.iter().any(|a| a["path"] == directory));
        profile["artifacts"].as_array_mut().unwrap().push(json!({
            "path": directory, "owner": "host", "kind": "evidence", "tracked": false
        }));
        ensure!(read(&opted, &path)? == profile);
    }
    for file in [MANIFEST, ".chrono-harness/worktree.json", ".chrono-harness/projects.json",
                 ".chrono-harness/maintenance-worker.toml", ".chrono-harness/setup-maintenance.sh"] {
        ensure!(text(&opted, file)? == text(&full, file)?);
    }
    let worker = toml(&full, ".chrono-harness/maintenance-worker.toml")?;
    ensure!(worker["tools"] == json!({"http:chrono-worktree": tools["http:chrono-worktree"]}));
    let disabled = samples.host("no-maintenance");
    let custom = samples.host("no-check");
    let mut request = read(&custom, ".chrono-harness/installer/request.json")?;
    ensure!(request["bind_registered"] == true);
    request["bind_registered"] = json!(false);
    ensure!(read(&custom, ".chrono-harness/installer/tools-only.json")? == request);
    ensure!(text(&custom, ".chrono-harness/.gitignore")?.lines().any(|line| line == "/bin/"));
    ensure!(!disabled.join(INSTALLER).join("tools-only.json").exists());
    for host in [custom.as_path(), Path::new(".")] {
        ensure!(
            read(host, ".chrono-harness/worktree.json")?["automatic_cleanup"]
                == ".chrono-harness/cleanup.json"
        );
        ensure!(read(host, ".chrono-harness/cleanup.json")? == cleanup);
        let deployed = toml(host, ".chrono-harness/maintenance-worker.toml")?;
        let worktree_pin = &toml(host, MANIFEST)?["tools"]["http:chrono-worktree"];
        ensure!(deployed["tools"] == json!({"http:chrono-worktree": worktree_pin}));
        ensure!(
            toml(host, MANIFEST)?["tasks"]["harness-setup"]["run"]
                == config["tasks"]["harness-setup"]["run"]
        );
    }
    ensure!(
        read(&disabled, ".chrono-harness/worktree.json")?
            .get("automatic_cleanup")
            .is_none()
    );
    ensure!(!text(&disabled, MANIFEST)?.contains("setup-maintenance.sh"));
    for host in [&selected, &disabled] {
        for path in [
            "cleanup.json",
            "setup-maintenance.sh",
            "maintenance-worker.toml",
        ] {
            ensure!(!host.join(".chrono-harness").join(path).exists());
        }
    }
    ensure!(
        toml(&selected, MANIFEST)?["tasks"]["harness-setup"]["run"]
            == "sh .chrono-harness/install-tools.sh"
    );
    let prior = samples.host("without-skills");
    let prior_tools = &toml(&prior, MANIFEST)?["tools"];
    ensure!(keys(prior_tools)? == keys(&toml(Path::new("."), MANIFEST)?["tools"])?);
    platform_registry(&prior, prior_tools)?;
    ensure!(tools["rust"] == json!({"version":"1.100.1","profile":"minimal"}));
    ensure!(tools["http:verus"]["version"] == "0.2026.12.06.d8ac11a");
    let mut expected = set(&[
        "http:chrono-cache",
        "http:chrono-ci",
        "http:chrono-diagnostics",
        "http:chrono-distribution",
        "http:chrono-harness",
        "http:chrono-host-bootstrap",
        "http:chrono-host-release",
        "http:chrono-inputs",
        "http:chrono-instructions",
        "http:chrono-judge-ci",
        "http:chrono-judge-cost",
        "http:chrono-judge-filemap",
        "http:chrono-judge-mixed",
        "http:chrono-judge-projects",
        "http:chrono-judge-registration",
        "http:chrono-judge-routes",
        "http:chrono-judge-workflow",
        "http:chrono-pr",
        "http:chrono-test-git",
        "http:chrono-test-git-profile",
        "http:chrono-worktree",
        "http:verus",
    ]);
    ensure!(keys(prior_tools)? == expected.iter().cloned().chain(["rust".into()]).collect());
    expected.insert("http:chrono-skills".into());
    for name in &expected {
        ensure!(keys(&tools[name]["platforms"])? == set(&["linux-x64", "macos-arm64"]));
    }
    expected.insert("rust".into());
    ensure!(keys(tools)? == expected);
    for name in ["default", "skills", "custom-skills", "upgraded", "without-skills", "rust-contracts"] {
        let host = samples.host(name);
        let enabled = matches!(name, "default" | "skills" | "custom-skills" | "upgraded");
        let saved: Value = serde_yaml_ng::from_str(&text(&host, ANSWERS)?)?;
        ensure!(rows(&saved["features"])?.contains(&json!("skills")) == enabled);
        ensure!(saved["rust_contracts"] == (name != "without-skills"));
        let request = read(&host, ".chrono-harness/installer/request.json")?;
        let skill = item(&request["tools"], "command", "chrono-skills");
        ensure!(skill.is_ok() == enabled);
        ensure!(toml(&host, SELECTED)?["tools"].get("http:chrono-skills").is_some() == enabled);
        if enabled {
            ensure!(skill?["repository"] == "chrono-harness/chrono-harness-skills");
            ensure!(text(&host, USAGE)?.contains("chrono-skills check"));
        }
    }
    for name in ["verus", "judge-ci-verus", "skills"] {
        let sample = samples.host(name);
        let declared = toml(&sample, MANIFEST)?;
        let d = &declared["tools"];
        let mut expected = set(&["rust", "http:verus"]);
        if name == "judge-ci-verus" {
            expected.extend(keys(&toml(&samples.host("judge-ci"), MANIFEST)?["tools"])?);
        } else if name == "skills" {
            expected.extend(set(&["http:chrono-skills", "http:chrono-harness",
                                  "http:chrono-judge-registration", "http:chrono-judge-routes"]));
            ensure!(!sample.join(CONFIG).exists());
            ensure!(!sample.join(".github/workflows/harness-check.yml").exists());
        }
        ensure!(keys(d)? == expected);
        for key in expected {
            ensure!(d[&key] == tools[&key]);
        }
        ensure!(!text(&sample, ANSWERS)?.contains("tool_dependencies:"));
    }
    ensure!(text(&selected, "AGENTS.md")?.contains("业务源码位于 src/。"));
    for (name, commands) in SELECTIONS {
        let host = samples.host(name);
        ensure!(
            text(&host, "AGENTS.md")?.lines().next()
                == Some("# chrono-harness/chrono-harness-copier project guide")
                && text(&host, USAGE)?.lines().next()
                    == Some("# chrono-harness/chrono-harness-copier tool guide")
                && !host.join(".chrono-harness/pr.json").exists()
        );
        let d = toml(&host, MANIFEST)?;
        let d = &d["tools"];
        let expected = commands
            .iter()
            .map(|c| format!("http:{c}"))
            .collect::<BTreeSet<_>>();
        ensure!(keys(d)? == expected);
        for k in expected {
            ensure!(d[&k] == tools[&k]);
        }
    }
    Ok(())
}

// The original render command accepts independent paths for these sixteen hosts.
// All other named samples are siblings of the third argument (the default host).
const RENDER_ARGUMENTS: [&[u8]; 16] = [
    b"empty",
    b"selected",
    b"default",
    b"diagnostics",
    b"host-bootstrap",
    b"host-release",
    b"inputs",
    b"judge-routes",
    b"judge-cost",
    b"worktree",
    b"judge-filemap",
    b"judge-mixed",
    b"judge-projects",
    b"judge-ci",
    b"judge-workflow",
    b"test-git",
];

struct Samples<'a> {
    directory: &'a Path,
    paths: &'a [PathBuf],
}

impl Samples<'_> {
    fn host(&self, name: &str) -> PathBuf {
        let slot = crate::policy::render_argument_slot(&RENDER_ARGUMENTS, name.as_bytes());
        match slot.and_then(|index| self.paths.get(index)) {
            Some(path) => path.to_owned(),
            None => self.directory.join(name),
        }
    }

    fn check(&self) -> Result<()> {
        installer(self)?;
        languages_and_workflows(self)?;
        retention(self)?;
        contracts(self)?;
        guides(self)?;
        tools(self)
    }
}

pub fn check(stage: &Path) -> Result<()> {
    Samples {
        directory: stage,
        paths: &[],
    }
    .check()
}

pub fn check_paths(paths: &[PathBuf]) -> Result<()> {
    let paths: &[PathBuf; RENDER_ARGUMENTS.len()] = paths
        .try_into()
        .map_err(|_| format!("render expects 16 host paths, received {}", paths.len()))?;
    let directory = paths[2].parent().unwrap_or(&paths[2]);
    Samples { directory, paths }.check()
}

const SELECTIONS: &[(&str, &[&str])] = &[
    ("cache", &["chrono-cache", "chrono-harness"]),
    (
        "registration",
        &[
            "chrono-harness",
            "chrono-judge-registration",
            "chrono-judge-routes",
        ],
    ),
    ("diagnostics", &["chrono-diagnostics"]),
    ("test-git", &["chrono-test-git", "chrono-test-git-profile"]),
    ("worktree", &["chrono-worktree"]),
    (
        "host-bootstrap",
        &[
            "chrono-harness",
            "chrono-host-bootstrap",
            "chrono-judge-registration",
        ],
    ),
    (
        "host-release",
        &[
            "chrono-harness",
            "chrono-host-bootstrap",
            "chrono-host-release",
            "chrono-judge-registration",
        ],
    ),
    (
        "inputs",
        &[
            "chrono-harness",
            "chrono-inputs",
            "chrono-judge-filemap",
            "chrono-judge-mixed",
            "chrono-judge-registration",
            "chrono-judge-routes",
        ],
    ),
    (
        "judge-workflow",
        &[
            "chrono-harness",
            "chrono-judge-projects",
            "chrono-judge-registration",
            "chrono-judge-routes",
            "chrono-judge-workflow",
        ],
    ),
    (
        "judge-projects",
        &[
            "chrono-harness",
            "chrono-judge-filemap",
            "chrono-judge-projects",
            "chrono-judge-registration",
            "chrono-judge-routes",
        ],
    ),
    (
        "judge-ci",
        &[
            "chrono-harness",
            "chrono-judge-ci",
            "chrono-judge-filemap",
            "chrono-judge-mixed",
            "chrono-judge-projects",
            "chrono-judge-registration",
            "chrono-judge-routes",
        ],
    ),
    (
        "judge-mixed",
        &[
            "chrono-harness",
            "chrono-judge-mixed",
            "chrono-judge-registration",
        ],
    ),
    (
        "judge-filemap",
        &[
            "chrono-harness",
            "chrono-judge-filemap",
            "chrono-judge-mixed",
            "chrono-judge-registration",
        ],
    ),
    (
        "judge-routes",
        &[
            "chrono-harness",
            "chrono-judge-filemap",
            "chrono-judge-registration",
            "chrono-judge-routes",
        ],
    ),
    (
        "judge-cost",
        &[
            "chrono-harness",
            "chrono-judge-cost",
            "chrono-judge-filemap",
            "chrono-judge-registration",
        ],
    ),
];
