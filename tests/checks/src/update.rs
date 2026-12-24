//! Exercise the host edit across successive real Copier renders.
use crate::policy::{accepts_merge, preserves_append};
use serde_json::{Value, json};
use std::{fs, path::Path};

const NOTE: &str = "保留这条宿主指令。\n";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn check(stage: &Path) -> Result<()> {
    let launcher = Path::new(".chrono-harness/ci/launch-hosted.sh");
    let default = stage.join("default");
    let selected = stage.join("operation-directories");
    let policy = ".chrono-harness/cleanup.json";
    let original = fs::read_to_string(default.join(policy))?;
    let local = original.replace("refs/heads/dev", "refs/heads/trunk");
    let enabled = fs::read_to_string(selected.join(policy))?;
    let merged = diffy::merge(&original, &local, &enabled)
        .map_err(|_| "operation selection conflicted with the host branch")?;
    let updated: Value = serde_json::from_str(&merged)?;
    if updated["retained_ref"] != "refs/heads/trunk"
        || updated["retained_producers"][0]["operations"] != json!(["audit.download", "audit.compare"])
        || diffy::merge(&enabled, &merged, &original).as_ref() != Ok(&local)
    {
        return Err("changing operation selection lost the host's retention settings".into());
    }
    if fs::read(default.join(launcher))? != fs::read(stage.join("upgraded").join(launcher))?
        || default.join(".chrono-harness/ci/seeds").exists()
        || stage.join("empty").join(launcher).exists()
    {
        return Err("incorrect CI bootstrap selection".into());
    }
    let mut previous = fs::read_to_string(stage.join("default/CLAUDE.md"))?;
    let mut host = format!("{previous}{NOTE}");
    for selection in ["test-git", "empty", "instructions"] {
        let rendered = stage.join(selection);
        let link = rendered.join("AGENTS.md");
        if fs::read_link(&link)? != Path::new("CLAUDE.md") {
            return Err(format!("{} should link to CLAUDE.md", link.display()).into());
        }
        let incoming = fs::read_to_string(&link)?;
        host = diffy::merge(&previous, &host, &incoming)
            .map_err(|_| "conflicting host and template edits to CLAUDE.md")?;
        if !accepts_merge(
            false,
            false,
            preserves_append(host.as_bytes(), incoming.as_bytes(), NOTE.as_bytes()),
        ) {
            return Err(format!(
                "{selection}: the merged guide changed the host note or incoming text"
            )
            .into());
        }
        previous = incoming;
        let rules = selection == "instructions";
        if host.contains("## job.wait") != rules
            || rendered
                .join("docs/licenses/trureturing-Apache-2.0.txt")
                .exists()
                != rules
        {
            return Err(format!("{selection}: unexpected rule or license").into());
        }
        match selection {
            "test-git" => {
                let config =
                    fs::read_to_string(rendered.join(".config/mise/conf.d/chrono-harness.toml"))?;
                let request: Value = serde_json::from_slice(&fs::read(
                    rendered.join(".chrono-harness/installer/request.json"),
                )?)?;
                let tool = json!({
                    "command": "chrono-test-git-profile",
                    "repository": "chrono-harness/chrono-harness-test-git",
                    "selector": "stable",
                });
                if !config.contains("http:chrono-test-git-profile")
                    || !request["tools"]
                        .as_array()
                        .is_some_and(|tools| tools.contains(&tool))
                    || rendered.join(".chrono-harness/pr.json").exists()
                {
                    return Err("test-git: invalid installer request, pin or PR selection".into());
                }
            }
            "empty"
                if rendered.join(".chrono-harness/install-tools.sh").exists()
                    || rendered
                        .join(".config/mise/conf.d/selected-chrono-harness.toml")
                        .exists() =>
            {
                return Err("empty: installer or selection remained".into());
            }
            _ => (),
        }
    }
    let local = host.replacen("## job.wait", "## 本地等待约定", 1);
    let empty = fs::read_to_string(stage.join("empty/CLAUDE.md"))?;
    if !accepts_merge(
        true,
        diffy::merge(&previous, &local, &empty).is_err(),
        false,
    ) {
        return Err("expected conflicting host and template edits to CLAUDE.md".into());
    }
    Ok(())
}
