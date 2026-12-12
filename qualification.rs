use std::{
    collections::BTreeMap,
    env, fs,
    os::unix::fs::symlink,
    path::Path,
    process::{Command, ExitCode},
};

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for item in fs::read_dir(dir).unwrap() {
            let p = item.unwrap().path();
            let key = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
            if p.is_dir() {
                out.insert(key, vec![]);
                visit(root, &p, out)
            } else {
                out.insert(key, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    visit(dir, dir, &mut out);
    out
}

fn main() -> ExitCode {
    if Path::new(&env::args().next().unwrap()).file_name().unwrap() == "mise" {
        let args: Vec<_> = env::args().skip(1).collect();
        assert_eq!(args, ["install"]);
        println!("mise {:?}", args);
        return ExitCode::from(env::var("MOCK_EXIT").unwrap().parse::<u8>().unwrap());
    }
    let base = env::current_dir().unwrap();
    let bin = base.join("mocks");
    fs::create_dir(&bin).unwrap();
    symlink(env::current_exe().unwrap(), bin.join("mise")).unwrap();
    let root = base.join("caller with spaces");
    let host = base.join("public host");
    let entry = host.join("install-tools.sh");
    fs::create_dir(&host).unwrap();
    let alias = base.join("alias.sh");
    symlink(&entry, &alias).unwrap();
    let mut count = 0;
    for variant in ["", "-default", "-selected", "-empty"] {
        let old = base.join(format!("old301{variant}/.chrono-harness"));
        let new = base.join(format!("copier301{variant}/.chrono-harness"));
        if !variant.is_empty() {
            assert_eq!(new.join("FILEMAP.json").exists(), variant == "-default");
        }
        if host.join("installer").is_symlink() {
            fs::remove_file(host.join("installer")).unwrap()
        }
        if variant != "-empty" {
            symlink(new.join("installer"), host.join("installer")).unwrap()
        }
        for mode in ["absolute", "relative", "link"] {
            let script = match mode {
                "absolute" => entry.as_path(),
                "relative" => Path::new("../public host/install-tools.sh"),
                _ => alias.as_path(),
            };
            let cases: &[usize] = match variant {
                "" => &[0, 1, 2, 3],
                "-empty" => &[0, 1],
                _ => &[0, 3],
            };
            for &case in cases {
                fs::create_dir(&root).unwrap();
                let cfg = root.join(".chrono-harness");
                if case >= 1 && variant == "" {
                    fs::create_dir(&cfg).unwrap();
                    fs::copy(old.join("install-policy.sh"), cfg.join("install-policy.sh")).unwrap();
                    if case >= 2 {
                        fs::copy(old.join("install-target.sh"), cfg.join("install-target.sh"))
                            .unwrap();
                    }
                }
                if case == 3 {
                    fs::create_dir_all(cfg.join("installer")).unwrap();
                    fs::write(cfg.join("installer/request.json"), b"wrong request").unwrap();
                }
                let before = snapshot(&root);
                let mut output = Vec::new();
                for which in [&old, &new] {
                    fs::copy(which.join("install-tools.sh"), &entry).unwrap();
                    let out = Command::new("/bin/sh")
                        .arg(script)
                        .current_dir(&root)
                        .env_clear()
                        .env("PATH", &bin)
                        .env("CHRONO_TOOL_CHANNEL", "!")
                        .env("MOCK_EXIT", if case == 1 { "37" } else { "0" })
                        .output()
                        .unwrap();
                    assert_eq!(snapshot(&root), before);
                    output.push((
                        out.status.code(),
                        out.stdout,
                        String::from_utf8(out.stderr).unwrap(),
                    ));
                }
                assert_eq!(output[0], output[1], "{variant} {mode} {case}");
                if variant == "-empty" {
                    assert_eq!(output[0].0, Some(if case == 1 { 37 } else { 0 }));
                } else if variant != "" || case >= 2 {
                    assert_eq!(output[0].2, "Invalid CHRONO_TOOL_CHANNEL.\n");
                } else {
                    assert!(output[0].2.contains(if case == 0 {
                        "install-policy.sh"
                    } else {
                        "install-target.sh"
                    }));
                }
                println!(
                    "host{variant} {mode} {case} exit={:?} streams and files matched",
                    output[0].0
                );
                count += 1;
                fs::remove_dir_all(&root).unwrap();
            }
        }
    }
    assert_eq!(count, 30);
    ExitCode::SUCCESS
}
