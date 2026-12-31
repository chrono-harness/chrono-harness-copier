//! Ordered acceptance samples exercised by developers and the two Copier workflows.
use super::checkout::*;
use serde_json::Value;
use std::{
    fs::{self, File},
    path::Path,
    process::Command,
};

pub(crate) fn release_hosts(root: &Path, stage: &Path) -> Result<(String, String)> {
    // Render the self-hosted publisher and both choices of the host release contract.
    let source_plan = fs::read_to_string(".chrono-harness/release.json")?;
    let mut binary: Value = serde_json::from_str(&source_plan)?;
    for (key, value) in [
        ("kind", "binary"),
        ("version_policy", "explicit"),
        ("binary", "demo"),
        ("build", "tools/build.sh"),
    ] {
        binary[key] = Value::from(value);
    }
    // Existing binary hosts may still have the old downstream setting in their saved answers.
    let mut saved_binary = binary.clone();
    saved_binary["consumer"] = serde_json::json!({"repository": "sample/previous-consumer"});
    let binary_plan = serde_json::to_string(&saved_binary)?;
    for kind in ["copier", "binary"] {
        let plan = if kind == "binary" {
            &binary_plan
        } else {
            &source_plan
        };
        run(copier(root)
            .args([
                "copy",
                "--defaults",
                "--vcs-ref",
                "HEAD",
                "-d",
                "features=[]",
                "-d",
            ])
            .arg(format!("release_plan={plan}"))
            .arg(".")
            .arg(stage.join(kind)))?;
        for name in ["plan.py", "publish.py"] {
            let entry = Path::new(".github/release").join(name);
            require(fs::read(&entry)? == fs::read(stage.join(kind).join(&entry))?)?;
        }
        let policy: Value = serde_json::from_slice(
            &fs::read(stage.join(kind).join(".chrono-harness/release.json"))?,
        )?;
        require(policy.get("consumer").is_none() && policy["kind"] == kind)?;
        let workflow: Value = serde_yaml_ng::from_slice(
            &fs::read(stage.join(kind).join(".github/workflows/release.yml"))?,
        ).map_err(|e| Failure::Native(e.into()))?;
        let inputs = &workflow["on"]["workflow_dispatch"]["inputs"];
        require(inputs.as_object().is_some_and(|fields| fields.len() == 1)
            && inputs["preview"]["required"] == true
            && inputs["preview"]["type"] == "string")?;
        let release = stage.join(kind).join(".github/release");
        require(!release.join("python").exists())?;
        require(fs::read(release.join("diagnostics.sh"))? == fs::read(".github/release/diagnostics.sh")?)?;
        let fetch = Path::new(".chrono-harness/installer/fetch.sh");
        require(fs::read(stage.join(kind).join(fetch))? == fs::read(fetch)?)?;
    }
    crate::diagnostics::check(root, stage)?;
    Ok((source_plan, binary_plan))
}

// Read the two instructions in delivery::branch_text. A true callback
// skips the indented block. The first return ends the observation.
fn delivery_result<'a>(
    body: &[&'a str],
    mut read: impl FnMut(&'a str) -> Option<bool>,
) -> Option<&'a str> {
    let mut skip = None;
    for &line in body {
        let statement = line.trim_start_matches(' ');
        let indent = line.len() - statement.len();
        if skip.is_some_and(|parent| indent > parent) {
            continue;
        }
        if let Some(value) = statement.strip_prefix("return ") {
            return Some(value);
        }
        let callback = statement.strip_prefix("if not ")?.strip_suffix("():")?;
        skip = read(callback)?.then_some(indent);
    }
    None
}

fn check_delivery_bodies(text: &str) -> Result<()> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty()).peekable();
    // The independent signature list has already fixed the names and order.
    while let Some(header) = lines.find_map(|line| line.strip_prefix("def ")) {
        let (rule, params) = header.strip_suffix("):").unwrap().split_once('(').unwrap();
        let args: Vec<_> = params.split(", ").collect();
        let mut body = Vec::new();
        while let Some(line) = lines.next_if(|line| !line.starts_with("def ")) {
            body.push(line);
        }
        for bits in 0..(1usize << args.len()) {
            let fact = |i: usize| bits & (1usize << i) != 0;
            let (expected, count) = if rule == "pull_count" {
                match (fact(0), fact(1)) {
                    (true, _) => ("'missing'", 1),
                    (false, true) => ("'unique'", 2),
                    (false, false) => ("'ambiguous'", 2),
                }
            } else {
                match (0..args.len()).find(|&i| !fact(i)) {
                    Some(i) => ("False", i + 1),
                    None => ("True", args.len()),
                }
            };
            let mut calls = Vec::new();
            let result = delivery_result(&body, |name| {
                calls.push(name);
                args.iter().position(|&arg| arg == name).map(fact)
            });
            if result != Some(expected) || calls != args[..count] {
                return say(&format!(
                    "unexpected --delivery {rule} inputs={bits:b}: got {result:?} via {calls:?}, expected {expected} via {:?}",
                    &args[..count]
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn check(root: &Path, stage: &Path) -> Result<()> {
    let verifier = stage.join("install-target");
    run(Command::new("mise")
        .env("MISE_EXEC_AUTO_INSTALL", "false")
        .args([
            "exec",
            "--",
            "verus",
            "--no-cheating",
            "--no-external-by-default",
            "--compile",
            "--edition=2021",
            "-o",
        ])
        .arg(&verifier)
        .arg("verification/install_target.rs"))?;
    // A rejected invocation must not leave a usable projection on stdout.
    for arg in [None, Some("--unknown")] {
        let rejected = Command::new(&verifier).args(arg).output()?;
        if !matches!(rejected.status.code(), Some(code) if code != 0)
            || !rejected.stdout.is_empty()
            || !String::from_utf8_lossy(&rejected.stderr)
                .contains("expected --render-selection or --delivery")
        {
            return say(&format!("unexpected projection for {arg:?}: {rejected:?}"));
        }
    }
    let output = stage.join("render-selection.jinja");
    run(Command::new(&verifier)
        .arg("--render-selection")
        .stdout(File::create(&output)?))?;
    run(Command::new("diff")
        .args(["-u", "render-selection.jinja"])
        .arg(output))?;
    // The proof covers the rule generator. Check the CLI's actual argument wiring.
    let delivery = Command::new(&verifier).arg("--delivery").output()?;
    succeed(delivery.status)?;
    require(delivery.stderr.is_empty())?;
    let text = std::str::from_utf8(&delivery.stdout).map_err(|e| Failure::Native(e.into()))?;
    let signatures = text.lines().filter_map(|line| line.strip_prefix("def "));
    if !signatures.eq([
        "codeql_source(repository, workflow, event, branch, completed, successful, commit):",
        "codeql_attempt(run, attempt):",
        "merge_candidate(commit, merged, branch, repository, dependabot):",
        "pull_count(empty, single):",
        "landed_pull(number, merged, time, commit, repository, branch, dependabot):",
        "actions_merge(actor, automatic):",
        "merge_parents(commit, pair, valid_oids, repository, second_is_head):",
        "preview_reference(different_tag, same_series, commit, source):",
        "published_preview(exists, public):",
        "recorded_landing(receipt, source, exact_notes):",
        "landing_workflow(product, enabled, workflow, repository, completed, successful):",
        "landing_enabled(copier, enabled):",
        "landing_publication(preview, has_receipt):",
    ]) {
        return say("unexpected --delivery signatures");
    }
    let pull = text
        .lines()
        .skip_while(|line| !line.starts_with("def pull_count("))
        .skip(1)
        .take_while(|line| !line.is_empty());
    if !pull.eq([
        "    if not empty():",
        "        if not single():",
        "            return 'ambiguous'",
        "        return 'unique'",
        "    return 'missing'",
    ]) {
        return say("unexpected --delivery pull_count output");
    }
    check_delivery_bodies(text)?;
    run(Command::new("node").args(["--test", "tests/roadmap.test.cjs"]))?;
    run(Command::new("python3")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .arg("tests/test_landed_dependency.py"))?;
    run(Command::new("uv")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .args([
            "run",
            "--no-project",
            "--python",
            ">=3.11",
            "python",
            "tests/test_publish_pin.py",
        ]))?;
    run(Command::new("python3")
        .arg("-B")
        .arg("tests/test_release.py"))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
        ])
        .arg(root)
        .arg(stage.join("default")))?;
    let upgraded = stage.join("upgraded");
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
            "-d",
            "tool_install_channels=pinned",
            "-d",
            r#"tool_versions={"chrono-harness":"preview","chrono-judge-registration":"preview","chrono-pr":"stable"}"#,
        ])
        .arg(root)
        .arg(&upgraded))?;
    let default = stage.join("default/.chrono-harness");
    let updated = upgraded.join(".chrono-harness");
    if fs::read(default.join("installer/request.json"))?
        == fs::read(updated.join("installer/request.json"))?
    {
        return say("missing installation selection change");
    }
    for file in [
        "config.json",
        "worktree.json",
        "workflow.json",
        "config-linux-x86_64.json",
        "config-macos-aarch64.json",
        "judges-linux-x86_64.json",
        "judges-macos-aarch64.json",
    ] {
        if fs::read(default.join(file))? != fs::read(updated.join(file))? {
            return say("an installation upgrade changed admission");
        }
    }
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "worktree_maintenance=false",
            "-d",
            "repository=sample/.github",
        ])
        .arg(root)
        .arg(stage.join("no-maintenance")))?;
    run(copier(root)
        .args([
            "copy", "--defaults", "--vcs-ref", "HEAD",
            "-d", "repository=sample/.github",
            "-d", r#"worktree_operations=["audit.download","audit.compare"]"#,
        ])
        .arg(root)
        .arg(stage.join("operation-directories")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
            "-d",
            "language=zh-CN",
        ])
        .arg(root)
        .arg(stage.join("chinese")))?;
    run(Command::new("grep")
        .args(["-Fxq", "repository: sample/.github"])
        .arg(stage.join("default/.chrono-harness/template-answers.yml")))?;
    run(Command::new("grep")
        .args(["-Fxq", "run = \".chrono-harness/bin/chrono-harness check\""])
        .arg(stage.join("default/.config/mise/conf.d/chrono-harness.toml")))?;
    run(Command::new("grep")
        .args(["-Fq", "'.chrono-harness/ci/bootstrap.sh'"])
        .arg(stage.join("default/.github/workflows/harness-check.yml")))?;
    // The previous complete selection remains eligible for native checks and maintenance.
    let previous: Value = serde_yaml_ng::from_slice(&fs::read(".chrono-harness/template-answers.yml")?)
        .map_err(|e| Failure::Native(e.into()))?;
    let excluded = stage.join("without-skills");
    run(copier(root)
        .args(["copy", "--defaults", "--vcs-ref", "HEAD", "-d", "repository=sample/.github", "-d"])
        .arg(format!("features={}", previous["features"]))
        .arg(root)
        .arg(&excluded))?;
    reject_answers(root, stage, "skills 需要 rust_contracts=true", &[
        "-d", r#"features=["skills"]"#, "-d", "rust_contracts=false",
    ])?;
    let mut missing = previous["features"].clone();
    let required = missing.as_array_mut().unwrap();
    required.retain(|name| name != "verus");
    required.push(Value::from("skills"));
    reject_answers(root, stage, "chrono-harness check 需要选中全部工具", &[
        "-d", &format!("features={missing}"), "-d", "generate_check=true",
        "-d", "check_command=chrono-harness check", "-d", "repository=sample/.github",
    ])?;
    // Replay a pinned host that had selected Verus before the per-function policy existed.
    let rust_host = stage.join("rust-contracts");
    run(Command::new("mkdir")
        .arg("-p")
        .arg(rust_host.join(".chrono-harness")))?;
    run(Command::new("sed")
        .arg("/^rust_contracts: /d; /^- skills$/d")
        .arg(updated.join("template-answers.yml"))
        .stdout(File::create(
            rust_host.join(".chrono-harness/template-answers.yml"),
        )?))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--overwrite",
            "--vcs-ref",
            "HEAD",
            "--answers-file",
            ".chrono-harness/template-answers.yml",
            ".",
        ])
        .arg(&rust_host))?;
    for path in [".chrono-harness/projects.json", ".chrono-harness/worktree.json",
                 ".chrono-harness/cleanup.json", ".chrono-harness/FILEMAP.json"] {
        require(fs::read(excluded.join(path))? == fs::read(rust_host.join(path))?)?;
    }
    let saved_path = rust_host.join(".chrono-harness/template-answers.yml");
    let saved = fs::read(&saved_path)?;
    let original: Value = serde_yaml_ng::from_slice(&saved)
        .map_err(|e| Failure::Native(e.into()))?;
    require(original["features"] == previous["features"] && original["rust_contracts"] == false)?;
    let fresh: Value = serde_yaml_ng::from_slice(&fs::read(default.join("template-answers.yml"))?)
        .map_err(|e| Failure::Native(e.into()))?;
    // Copier normally writes a YAML boolean. A manually quoted refusal is
    // also parsed as false and must not silently turn into consent.
    let quoted = String::from_utf8(saved.clone())
        .map_err(|e| Failure::Native(e.into()))?
        .replace("rust_contracts: false", "rust_contracts: 'false'");
    require(quoted.as_bytes() != saved)?;
    for (name, refusal) in [("quoted", quoted.as_bytes()), ("saved", saved.as_slice())] {
        fs::write(&saved_path, refusal)?;
        rejected(
            copier(root)
                .args(["copy", "--defaults", "--overwrite", "--vcs-ref", "HEAD", "--answers-file",
                       ".chrono-harness/template-answers.yml", "-d"])
                .arg(format!("features={}", fresh["features"]))
                .arg(root)
                .arg(&rust_host),
            &stage.join(format!("{name}-contract-conflict.log")),
            "Accepted skills with saved rust_contracts=false",
            "skills requires rust_contracts=true",
        )?;
        require(fs::read(&saved_path)? == refusal)?;
    }
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--overwrite",
            "--vcs-ref",
            "HEAD",
            "--answers-file",
            ".chrono-harness/template-answers.yml",
            "-d",
            "rust_contracts=true",
            ".",
        ])
        .arg(&rust_host))?;
    let custom_host = stage.join("custom-rust-contracts");
    run(Command::new("mkdir")
        .arg("-p")
        .arg(custom_host.join(".chrono-harness")))?;
    run(Command::new("cp")
        .arg(excluded.join(".chrono-harness/projects.json"))
        .arg(custom_host.join(".chrono-harness/projects.json")))?;
    run(Command::new("cp")
        .arg(excluded.join(".chrono-harness/FILEMAP.json"))
        .arg(custom_host.join(".chrono-harness/FILEMAP.json")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--overwrite",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[]",
            "-d",
            "rust_contracts=true",
            "-d",
            "generate_check=false",
            "-d",
            "language=zh-CN",
            ".",
        ])
        .arg(&custom_host))?;
    run(Command::new("cmp")
        .arg(excluded.join(".chrono-harness/projects.json"))
        .arg(custom_host.join(".chrono-harness/projects.json")))?;
    run(Command::new("cmp")
        .arg(excluded.join(".chrono-harness/FILEMAP.json"))
        .arg(custom_host.join(".chrono-harness/FILEMAP.json")))?;
    let custom_skills = stage.join("custom-skills");
    fs::create_dir_all(custom_skills.join(".chrono-harness"))?;
    for path in ["projects.json", "FILEMAP.json", "template-answers.yml"] {
        fs::copy(custom_host.join(".chrono-harness").join(path),
                 custom_skills.join(".chrono-harness").join(path))?;
    }
    run(copier(root)
        .args(["copy", "--defaults", "--overwrite", "--vcs-ref", "HEAD", "--answers-file",
               ".chrono-harness/template-answers.yml", "-d", r#"features=["skills"]"#])
        .arg(root)
        .arg(&custom_skills))?;
    for path in [".chrono-harness/projects.json", ".chrono-harness/FILEMAP.json"] {
        require(fs::read(excluded.join(path))? == fs::read(custom_skills.join(path))?)?;
    }
    // Replay the saved answers from an actual default host, changing only its features.
    let answers = ".chrono-harness/template-answers.yml";
    let saved_host = stage.join("saved-native-check");
    run(Command::new("mkdir")
        .arg("-p")
        .arg(saved_host.join(".chrono-harness")))?;
    run(Command::new("cp")
        .arg(stage.join("default").join(answers))
        .arg(saved_host.join(answers)))?;
    for features in ["[\"test-git\"]", "[\"instructions\"]", "[]"] {
        rejected(
            copier(root)
                .args(["copy", "--defaults", "--vcs-ref", "HEAD", "--answers-file"])
                .arg(answers)
                .arg("-d")
                .arg(format!("features={features}"))
                .arg(".")
                .arg(&saved_host),
            &stage.join("saved-native-check.log"),
            &format!("Accepted saved chrono-harness check with features={features}"),
            "chrono-harness check requires all tools",
        )?;
        run(Command::new("cmp")
            .arg(stage.join("default").join(answers))
            .arg(saved_host.join(answers)))?;
        require(
            !saved_host
                .join(".github/workflows/harness-check.yml")
                .exists(),
        )?;
    }
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--overwrite",
            "--vcs-ref",
            "HEAD",
            "--answers-file",
        ])
        .arg(answers)
        .args([
            "-d",
            "features=[\"test-git\"]",
            "-d",
            "check_command=python3 check.py",
            ".",
        ])
        .arg(&saved_host))?;
    run(Command::new("grep")
        .args(["-Fxq", "run = \"python3 check.py\""])
        .arg(saved_host.join(".config/mise/conf.d/chrono-harness.toml")))?;
    run(Command::new("grep")
        .args(["-Fq", "run: mise run harness-check"])
        .arg(saved_host.join(".github/workflows/harness-check.yml")))?;
    require(!saved_host.join(".chrono-harness/config.json").exists())?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--overwrite",
            "--vcs-ref",
            "HEAD",
            "--answers-file",
        ])
        .arg(answers)
        .args(["-d", "features=[\"instructions\"]", "."])
        .arg(&saved_host))?;
    run(Command::new("grep")
        .args(["-Fxq", "run = \"python3 check.py\""])
        .arg(saved_host.join(".config/mise/conf.d/chrono-harness.toml")))?;
    const EMPTY_ANSWERS: &[&str] = &[
        "-d",
        "features=[]",
        "-d",
        "repository=chrono-harness/chrono-harness-copier",
        "-d",
        "dependabot_updates=[]",
        "-d",
        "github_templates=false",
        "-d",
        "manage_roadmap=false",
    ];
    run(copier(root)
        .args(["copy", "--defaults", "--vcs-ref", "HEAD"])
        .args(EMPTY_ANSWERS)
        .arg(".")
        .arg(stage.join("empty")))?;
    run(copier(root)
        .args(["copy", "--defaults", "--vcs-ref", "HEAD"])
        .args(EMPTY_ANSWERS)
        .args(["-d", "registered_check=true", "."])
        .arg(stage.join("empty-data-override")))?;
    fs::write(
        stage.join("registered-settings.yml"),
        "defaults:\n  registered_check: true\n",
    )?;
    run(copier(root)
        .args(["copy", "--defaults", "--vcs-ref", "HEAD"])
        .args(EMPTY_ANSWERS)
        .arg(".")
        .arg(stage.join("empty-settings-override"))
        .env(
            "COPIER_SETTINGS_PATH",
            stage.join("registered-settings.yml"),
        ))?;
    for host in ["empty-data-override", "empty-settings-override"] {
        compare_renders(&stage.join("empty"), &stage.join(host), stage)?;
    }
    run(copier(root)
        .args(["copy", "--defaults", "--vcs-ref", "HEAD"])
        .args(EMPTY_ANSWERS)
        .args([
            "-d",
            "registered_check=true",
            "-d",
            "generate_check=true",
            "-d",
            "check_command=python3 check.py",
            ".",
        ])
        .arg(stage.join("empty-custom-check")))?;
    require(
        stage
            .join("empty-custom-check/.chrono-harness/install-tools.sh")
            .is_file(),
    )?;
    require(
        !stage
            .join("empty-custom-check/.chrono-harness/FILEMAP.json")
            .exists(),
    )?;
    require(!stage.join("empty-custom-check/.chrono-harness/ci").exists())?;
    run(Command::new("grep")
        .args(["-Fq", "run = \"python3 check.py\""])
        .arg(stage.join("empty-custom-check/.config/mise/conf.d/chrono-harness.toml")))?;
    run(Command::new("grep")
        .args(["-Fq", "run: mise run harness-check"])
        .arg(stage.join("empty-custom-check/.github/workflows/harness-check.yml")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
            "-d",
            "registered_check=true",
            "-d",
            "generate_check=false",
            ".",
        ])
        .arg(stage.join("no-check")))?;
    require(
        !stage
            .join("no-check/.github/workflows/harness-check.yml")
            .exists(),
    )?;
    require(!stage.join("no-check/.chrono-harness/FILEMAP.json").exists())?;
    require(!stage.join("no-check/.chrono-harness/ci").exists())?;
    require(
        stage
            .join("no-check/.chrono-harness/install-tools.sh")
            .is_file(),
    )?;
    if Command::new("grep")
        .args(["-Fq", "[tasks.harness-check]"])
        .arg(stage.join("no-check/.config/mise/conf.d/chrono-harness.toml"))
        .status()?
        .success()
    {
        return say("Generated a check task for generate_check=false");
    }
    // Exercise the native update list in existing render cases.
    let updates = "[{\"package-ecosystem\":\"cargo\",\"directories\":[\"/crates/a\",\"/crates/b\"],\"schedule\":{\"interval\":\"daily\"},\"groups\":{\"rust\":{\"patterns\":[\"*\"]}}},{\"package-ecosystem\":\"github-actions\",\"directory\":\"/\",\"schedule\":{\"interval\":\"weekly\"},\"target-branch\":\"release\"}]";
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[\"pr\"]",
            "-d",
            "repository=chrono-harness/chrono-harness-copier",
            "-d",
        ])
        .arg(format!("dependabot_updates={updates}"))
        .args([
            "-d",
            "check_landed_dependencies=true",
            "-d",
            "project_guide=业务源码位于 src/。",
            "-d",
            "generate_check=true",
            "-d",
            "registered_check=true",
            "-d",
            "check_command=python3 check.py",
            ".",
        ])
        .arg(stage.join("selected")))?;
    run(Command::new("cmp")
        .arg(".github/workflows/dependabot-auto-merge.yml")
        .arg(stage.join("selected/.github/workflows/dependabot-auto-merge.yml")))?;
    let restricted = stage.join("compatible-dependabot");
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/compatible",
            "-d",
            "dependabot_compatible_only=true",
            ".",
        ])
        .arg(&restricted))?;
    let yaml = fs::read(restricted.join(".github/workflows/dependabot-auto-merge.yml"))?;
    let workflow: Value =
        serde_yaml_ng::from_slice(&yaml).map_err(|e| Failure::Native(e.into()))?;
    let classify = &workflow["jobs"]["classify"];
    let write = &workflow["jobs"]["auto-merge"];
    let steps = &classify["steps"];
    let prefix = "chrono-harness/chrono-harness-host-release@";
    let pin = steps[1]["uses"]
        .as_str()
        .and_then(|s| s.strip_prefix(prefix))
        .unwrap_or("");
    if classify["permissions"] != serde_json::json!({"contents":"read","pull-requests":"read"})
        || steps.as_array().map(Vec::len) != Some(3)
        || steps[0]["id"] != "metadata"
        || steps[1]["id"] != "classifier"
        || pin.len() != 40
        || !pin.bytes().all(|c| c.is_ascii_hexdigit())
        || steps[2]["env"]["UPDATE_CLASSIFIER"] != "${{ steps.classifier.outputs.executable }}"
        || steps[2]["env"]["UPDATES"] != "${{ steps.metadata.outputs.updated-dependencies-json }}"
        || steps[2]["id"] != "classify"
        || steps[2]["shell"] != "python"
        || steps[2]["run"].as_str().map(str::trim)
            != Some(include_str!("../../../verification/compatible_update.py").trim())
        || classify["outputs"]["eligible"] != "${{ steps.classify.outputs.eligible }}"
        || write["needs"] != "classify"
        || write["if"] != "needs.classify.outputs.eligible == 'true'"
        || write["steps"][0]["env"]["HEAD_SHA"] != "${{ github.event.pull_request.head.sha }}"
        || !write["steps"][0]["run"]
            .as_str()
            .is_some_and(|s| s.contains("expectedHeadOid: $head"))
    {
        return say("Dependabot classification must precede the separate head-bound write job");
    }
    let request = write["steps"][0]["run"].as_str().unwrap_or_default();
    if !request.contains("pullRequest { id headRefOid }") || request.contains("autoMergeRequest") {
        return say("Dependabot must request only the PR id and head without reading autoMergeRequest");
    }
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[\"instructions\",\"ci\",\"pr\"]",
            "-d",
            "repository=sample/component-ci",
            "-d",
            "generate_check=true",
            "-d",
            "check_component_actions=[\"chrono-instructions\",\"chrono-ci\"]",
            "-d",
            "check_command=chrono-instructions rules --host-root .",
            ".",
        ])
        .arg(stage.join("component-ci")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[]",
            "-d",
            "dev_branch=",
            "-d",
        ])
        .arg(format!("dependabot_updates={updates}"))
        .args(["-d", "local_check_retention=true"])
        .arg(root)
        .arg(stage.join("local-check-retention")))?;
    run(copier(root).args(["copy", "--defaults", "--vcs-ref", "HEAD", "-d", "features=[]", "-d", "local_check_retention=true", "-d"]).arg(format!("dependabot_updates={updates}")).args(["-d", "dependabot_auto_merge=false", "-d", "native_check_keep_seconds=45", "-d", "expire_local_check_slots=[\".chrono-harness/state/collection/check.json\",\".chrono-harness/state/other/a b.json\"]"]).arg(root).arg(stage.join("expiring-checks")))?;
    rejected(
        copier(root)
            .args([
                "copy",
                "--defaults",
                "--vcs-ref",
                "HEAD",
                "-d",
                "features=[]",
                "-d",
                "local_check_retention=true",
                "-d",
                "expire_local_check_slots=[\".chrono-harness/state/../ci/report.json\"]",
            ])
            .arg(root)
            .arg(stage.join("invalid-checks")),
        &stage.join("invalid-checks.log"),
        "accepted a report path outside the state directory",
        "Enter a fixed file path under .chrono-harness/state/",
    )?;
    let (source_plan, binary_plan) = release_hosts(root, stage)?;
    // The setup-owned retention policy is part of the combined host's first commit.
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/retained-release",
            "-d",
            "local_check_retention=true",
            "-d",
        ])
        .arg(format!("release_plan={source_plan}"))
        .arg(".")
        .arg(stage.join("retained-release")))?;
    // A host can keep roadmap automation while opting out of every locally installed tool.
    require(
        !stage
            .join("copier/.config/mise/conf.d/chrono-harness.toml")
            .exists(),
    )?;
    require(
        !stage
            .join("empty/.chrono-harness/install-tools.sh")
            .exists(),
    )?;
    require(
        stage
            .join("default/.chrono-harness/ci/host_adapters.rs")
            .is_file(),
    )?;
    run(copier(root).args(["copy", "--defaults", "--vcs-ref", "HEAD", "-d", "repository=sample/strict-example", "-d", "dev_branch=", "-d", "check_os=macos-15", "-d", "required_check=Host check", "-d", "strict_host_adapters={\"binary\":\"chrono-example\",\"verus_macro_crate\":\"chrono_example\",\"ci_tools\":[\"chrono-harness\",\"verus\"]}", "."]).arg(stage.join("strict")))?;
    let digest = file_sha(&stage.join("strict/.chrono-harness/install-tools.sh"))?;
    run(Command::new("grep")
        .arg("-Fq")
        .arg(&digest)
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    fs::write(
        stage.join("copier-settings.yml"),
        "defaults:\n  install_tools: false\n  registered_check: false\n",
    )?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
        ])
        .arg(root)
        .arg(stage.join("settings-override"))
        .env("COPIER_SETTINGS_PATH", stage.join("copier-settings.yml")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "repository=sample/.github",
            "-d",
            "install_tools=false",
            "-d",
            "registered_check=false",
        ])
        .arg(root)
        .arg(stage.join("data-override")))?;
    for host in ["settings-override", "data-override"] {
        compare_renders(&stage.join("default"), &stage.join(host), stage)?;
    }
    let digest = roadmap_sha(&stage.join("strict/.github/workflows/issue-roadmap.yml"))?;
    run(Command::new("grep")
        .arg("-Fq")
        .arg(&digest)
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    run(Command::new("grep")
        .args(["-Fq", "use chrono_example::verus;"])
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    run(Command::new("grep")
        .args(["-Fq", "set -- chrono-harness verus"])
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    run(Command::new("grep")
        .args(["-Fq", "$RUNNER_TEMP/example-mise.XXXXXXXX"])
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    run(Command::new("grep")
        .args(["-Fq", "let selected = true;"])
        .arg(stage.join("strict/.chrono-harness/ci/host_adapters.rs")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[]",
            "-d",
        ])
        .arg(format!("dependabot_updates={updates}"))
        .args([
            "-d",
            "roadmap_actions_lock=true",
            "-d",
            "strict_host_adapters={\"verus_macro_crate\":\"vstd\"}",
            ".",
        ])
        .arg(stage.join("strict-roadmap-lock")))?;
    run(Command::new("grep")
        .args([
            "-Fq",
            "include_str!(\"../../.github/workflows/actions.lock\")",
        ])
        .arg(stage.join("strict-roadmap-lock/.chrono-harness/ci/host_adapters.rs")))?;
    run(copier(root).args(["copy", "--defaults", "--vcs-ref", "HEAD", "-d", "features=[\"cache\"]", "-d", "manage_roadmap=false", "-d", "strict_host_adapters={\"binary\":\"chrono-example\",\"verus_macro_crate\":\"chrono_example\",\"ci_tools\":[\"verus\"]}", "."]).arg(stage.join("strict-without-instructions")))?;
    if Command::new("grep")
        .args(["-Fq", "fn deployed_roadmap"])
        .arg(stage.join("strict-without-instructions/.chrono-harness/ci/host_adapters.rs"))
        .status()?
        .success()
    {
        return say("Strict adapter references an unselected roadmap");
    }
    run(Command::new("grep")
        .args(["-Fq", "let selected = false;"])
        .arg(stage.join("strict-without-instructions/.chrono-harness/ci/host_adapters.rs")))?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[\"test-git\"]",
            "-d",
            "manage_roadmap=false",
            "-d",
            "strict_host_adapters={\"verus_macro_crate\":\"vstd\"}",
            ".",
        ])
        .arg(stage.join("strict-install")))?;
    let digest = file_sha(&stage.join("strict-install/.chrono-harness/install-tools.sh"))?;
    let strict_adapter = stage.join("strict-install/.chrono-harness/ci/host_adapters.rs");
    run(Command::new("grep")
        .arg("-Fq")
        .arg(&digest)
        .arg(&strict_adapter))?;
    run(Command::new("grep")
        .args(["-Fxq", "use vstd::prelude::verus;"])
        .arg(&strict_adapter))?;
    if Command::new("grep")
        .args(["-Eq", "fn (installer|workflow|deployed_roadmap)\\("])
        .arg(&strict_adapter)
        .status()?
        .success()
    {
        return say("Installation-only adapter references CI, release or roadmap files");
    }
    run(Command::new("cmp")
        .arg(".github/workflows/release.yml")
        .arg(stage.join("copier/.github/workflows/release.yml")))?;
    run(Command::new("grep")
        .args(["-q", "^  build:"])
        .arg(stage.join("binary/.github/workflows/release.yml")))?;
    let pin_plan = {
        let mut plan: Value = serde_json::from_str(&binary_plan)?;
        plan["dependabot_pin"] = Value::Bool(true);
        serde_json::to_string(&plan)?
    };
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[]",
            "-d",
        ])
        .arg(format!("release_plan={pin_plan}"))
        .arg(".")
        .arg(stage.join("pin-publisher")))?;
    run(Command::new("cmp")
        .arg(".github/release/publish_pin.py")
        .arg(stage.join("pin-publisher/.github/release/publish_pin.py")))?;
    run(Command::new("grep")
        .args(["-Fq", "Publish the stable component recipe"])
        .arg(stage.join("pin-publisher/.github/workflows/release.yml")))?;
    require(!stage.join("empty/.github/workflows/release.yml").exists())?;
    require(!stage.join("empty/.github/release").exists())?;
    require(!stage.join("empty/.github/delivery_decisions.py").exists())?;
    require(!stage.join("selected/.github/delivery_decisions.py").exists())?;
    for tool in [
        "instructions",
        "cache",
        "registration",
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
        "verus",
        "skills",
    ] {
        run(copier(root)
            .args([
                "copy",
                "--defaults",
                "--vcs-ref",
                "HEAD",
                "-d",
                "repository=chrono-harness/chrono-harness-copier",
                "-d",
            ])
            .arg(format!(r#"features=["{tool}"]"#))
            .arg(".")
            .arg(stage.join(tool)))?;
    }
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[\"judge-ci\",\"verus\"]",
            ".",
        ])
        .arg(stage.join("judge-ci-verus")))?;
    run(copier(root).args(["copy", "--defaults", "--vcs-ref", "HEAD", "-d", "features=[\"test-git\"]", "-d", "tool_install_channels=stable", "-d", "tool_versions={\"chrono-test-git\":\"v1.2.3\",\"chrono-test-git-profile\":\"preview\"}", "."]).arg(stage.join("install-channels")))?;
    crate::render::check(stage).map_err(Failure::Native)?;
    crate::update::check(stage).map_err(Failure::Native)?;
    // Validate the expected first diagnostic for each invalid selection.
    for incompatible in [
        "features=[]",
        "worktree_maintenance=false",
        "check_command=./check.sh",
        r#"tool_versions={"chrono-worktree":"v0.2.1"}"#,
    ] {
        reject_answers(root, stage, "受管操作需要", &[
            "-d", "repository=sample/.github", "-d", incompatible,
            "-d", r#"worktree_operations=["audit.download"]"#,
        ])?;
    }
    for invalid in [
        r#"{"task":"sh"}"#, r#"[42]"#, r#"["../task"]"#,
        r#"["audit.download","audit.download"]"#, r#"["sh -c id"]"#,
        r#"["validate.delta"]"#, r#"["bootstrap.build"]"#,
    ] {
        reject_answers(root, stage, "操作 ID", &[
            "-d", "repository=sample/.github", "-d", &format!("worktree_operations={invalid}"),
        ])?;
    }
    let invalid_pin_plan = {
        let mut value: Value = serde_json::from_str(&source_plan)?;
        value["dependabot_pin"] = Value::Bool(true);
        serde_json::to_string(&value)?
    };
    reject_answers(
        root,
        stage,
        "请输入 owner/name",
        &[
            "-d",
            "features=[\"pr\"]",
            "-d",
            "repository=bad",
            "-d",
            "tool_install_channels=bad",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "请输入 owner/name",
        &["-d", "repository=sample/.github-extra"],
    )?;
    reject_answers(
        root,
        stage,
        "请输入 owner/name",
        &["-d", "repository=sample/.github\n"],
    )?;
    reject_answers(
        root,
        stage,
        "请输入 owner/name",
        &["-d", "repository=sample/valid-repo\n"],
    )?;
    reject_answers(
        root,
        stage,
        "需要 pinned、stable、preview 或精确 v 版本标签",
        &[
            "-d",
            "features=[]",
            "-d",
            "tool_install_channels=bad",
            "-d",
            "tool_versions=[]",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "需要工具命令名到精确标签的对象",
        &["-d", "features=[]", "-d", "tool_versions=[]"],
    )?;
    reject_answers(
        root,
        stage,
        "需要已选组织工具名和 stable、preview 或精确 v 版本标签",
        &[
            "-d",
            "features=[]",
            "-d",
            "tool_versions={\"chrono-test-git-profile\":\"preview\"}",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "需要已选组织工具名和 stable、preview 或精确 v 版本标签",
        &[
            "-d",
            "features=[\"test-git\"]",
            "-d",
            "tool_versions={\"chrono-test-git\":\"pinned\"}",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "dependabot_pin 只适用于二进制发布",
        &[
            "-d",
            "features=[]",
            "-d",
            &format!("release_plan={invalid_pin_plan}"),
        ],
    )?;
    reject_answers(
        root,
        stage,
        "原生检查目录保留秒数必须在 0 到 18446744073709551615 之间",
        &[
            "-d",
            "native_check_keep_seconds=-1",
            "-d",
            "expire_local_check_slots={}",
            "-d",
            "local_check_retention=true",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "原生检查目录保留秒数必须在 0 到 18446744073709551615 之间",
        &["-d", "native_check_keep_seconds=18446744073709551616"],
    )?;
    reject_answers(
        root,
        stage,
        "报告路径必须是数组",
        &[
            "-d",
            "local_check_retention=true",
            "-d",
            "expire_local_check_slots={}",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "每项报告路径都必须是字符串",
        &[
            "-d",
            "local_check_retention=true",
            "-d",
            "expire_local_check_slots=[\"invalid\",\"invalid\",7]",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "报告路径必须唯一",
        &[
            "-d",
            "local_check_retention=true",
            "-d",
            "expire_local_check_slots=[\"invalid\",\"invalid\"]",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "必须填写 .chrono-harness/state/",
        &[
            "-d",
            "local_check_retention=true",
            "-d",
            "expire_local_check_slots=[\".chrono-harness/state/path[1]\"]",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "请填写 verus_macro_crate",
        &[
            "-d",
            "native_check_keep_seconds=-1",
            "-d",
            "strict_host_adapters={\"verus_macro_crate\":\"vstd\",\"binary\":\"demo\"}",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "请填写有效的发布程序名与非空且唯一的 CI 工具清单",
        &[
            "-d",
            "strict_host_adapters={\"verus_macro_crate\":\"vstd\",\"binary\":\"demo\",\"ci_tools\":[\"bad\",\"Bad\"]}",
        ],
    )?;
    reject_answers(
        root,
        stage,
        "CI 工具名只接受小写字母、数字和连字符",
        &[
            "-d",
            "strict_host_adapters={\"verus_macro_crate\":\"vstd\",\"binary\":\"demo\",\"ci_tools\":[{}]}",
        ],
    )?;
    run(copier(root)
        .args([
            "copy",
            "--defaults",
            "--vcs-ref",
            "HEAD",
            "-d",
            "features=[]",
            "-d",
            "local_check_retention=true",
            "-d",
            "native_check_keep_seconds=18446744073709551615",
            "-d",
            "expire_local_check_slots=[\".chrono-harness/state/A\",\".chrono-harness/state/a\"]",
            ".",
        ])
        .arg(stage.join("maximum-retention")))?;
    run(Command::new("grep")
        .args(["-Fq", "native-scratch maintain 18446744073709551615"])
        .arg(stage.join("maximum-retention/.config/mise/conf.d/chrono-harness.toml")))?;
    run(Command::new("grep")
        .args(["-Fq", "\".chrono-harness/state/A\""])
        .arg(stage.join("maximum-retention/.chrono-harness/maintain-checks.json")))?;
    run(Command::new("grep")
        .args(["-Fq", "\".chrono-harness/state/a\""])
        .arg(stage.join("maximum-retention/.chrono-harness/maintain-checks.json")))?;
    Ok(())
}

fn reject_answers(root: &Path, stage: &Path, message: &str, answers: &[&str]) -> Result<()> {
    let mut command = copier(root);
    command
        .args([
            "copy",
            "-d",
            "language=zh-CN",
            "--defaults",
            "--vcs-ref",
            "HEAD",
        ])
        .args(answers)
        .arg(".")
        .arg(stage.join("rejected"));
    rejected(
        &mut command,
        &stage.join("rejected.log"),
        &format!(
            "unexpectedly accepted Copier answers: {}",
            answers.join(" ")
        ),
        message,
    )
}
