use super::*;
use chrono_host_release::verified_recipe::template_publish::host::notes_json;
use sha2::{Digest, Sha256};
use std::path::Path;

const MAC: &str = "chrono-pr-macos-aarch64";
const LINUX: &str = "chrono-pr-linux-x86_64";

fn assets(dir: &Path, changed: Option<&str>) -> Result<Value, String> {
    let digest = |data: &[u8]| {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let mut rows = vec![];
    let mut sums = String::new();
    for name in [MAC, LINUX] {
        let data = if Some(name) == changed {
            format!("{name}!")
        } else {
            name.to_owned()
        };
        std::fs::write(dir.join(name), &data).map_err(|e| e.to_string())?;
        let hash = digest(data.as_bytes());
        sums += &format!("{hash}  {name}\n");
        rows.push(json!({"name":name,"state":"uploaded","digest":format!("sha256:{hash}")}));
    }
    std::fs::write(dir.join("SHA256SUMS"), &sums).map_err(|e| e.to_string())?;
    rows.push(json!({"name":"SHA256SUMS","state":"uploaded","digest":format!("sha256:{}",digest(sums.as_bytes()))}));
    Ok(json!(rows))
}
fn record(draft: bool, assets: Value, body: &str) -> Value {
    json!({"id":12,"tag_name":TAG,"target_commitish":SHA,"draft":draft,"prerelease":true,"assets":assets,"body":body})
}
fn head() -> Call {
    http_ok(
        &format!("git/ref/tags/{TAG}"),
        named_ref(&format!("tags/{TAG}"), SHA),
    )
}
fn local_gh(args: Vec<String>) -> Call {
    Call {
        args,
        reply: Reply {
            exit: 0,
            stdout: vec![],
        },
    }
}

fn inputs(dist: &Path, release: &Value, changed: Option<&str>) -> Result<(Vec<Call>, Env), String> {
    let (reads, mut env, _) = origin_inputs(1, false, dist, changed)?;
    env.0.extend(publisher_env(dist, "preview", TAG).0);
    let mut calls = vec![
        fixed_config(REPOSITORY, SHA, &release_config("0.1.0")),
        http_ok(&format!("releases/tags/{TAG}"), release.clone()),
    ];
    calls.extend(reads);
    calls.push(head());
    Ok((calls, env))
}
pub(super) fn replay() -> Result<(), String> {
    let original = tempfile::tempdir().map_err(|e| e.to_string())?;
    let published = record(false, assets(original.path(), None)?, "original");
    for changed in [None, Some(MAC), Some(LINUX)] {
        let dist = tempfile::tempdir().map_err(|e| e.to_string())?;
        assets(dist.path(), changed)?;
        let (mut calls, env) = inputs(dist.path(), &published, changed)?;
        if changed.is_none() {
            calls.push(local_gh(vec!["release".into(), "download".into()]));
        }
        let result = run_with_download(calls, vec![], &env, Some(original.path().to_path_buf()));
        if changed.is_some() {
            expect_error(result, "existing release asset differs")?;
        } else {
            result?;
        }
    }
    Ok(())
}
#[derive(PartialEq, Clone, Copy)]
enum Draft {
    Missing,
    InvalidAsset,
    RepairNotes,
    IncorrectNotes,
}
fn draft(case: Draft) -> Result<(), String> {
    let dist = tempfile::tempdir().map_err(|e| e.to_string())?;
    let all = assets(dist.path(), None)?;
    let notes = format!(
        "Preview of {SHA}\n\nBuild origins\n\n```json\n{}\n```",
        notes_json(&binary_origins(1, false)?, true)?
    );
    let mut current = record(true, all.clone(), &notes);
    if matches!(case, Draft::Missing | Draft::InvalidAsset) {
        current["assets"]
            .as_array_mut()
            .unwrap()
            .retain(|row| row["name"] != LINUX);
        if case == Draft::InvalidAsset {
            current["assets"][0]["digest"] = json!(format!("sha256:{}", "f".repeat(64)));
        }
    } else {
        current["body"] = json!(format!("{notes} "));
    }
    let (mut calls, env) = inputs(dist.path(), &current, None)?;
    let mut bodies = vec![];
    if case == Draft::InvalidAsset {
        return expect_error(
            run_publisher(calls, bodies, &env),
            "existing release asset differs",
        );
    }
    calls.extend([head(), http_ok("releases/12", current), head()]);
    if case == Draft::Missing {
        calls.push(local_gh(vec![
            "release".into(),
            "upload".into(),
            TAG.into(),
            dist.path().join(LINUX).display().to_string(),
            "--repo".into(),
            REPOSITORY.into(),
        ]));
    } else {
        calls.push(patch("releases/12", json!({"id":12})));
        bodies.push(json!({"body":notes}));
    }
    let mut final_read = record(true, all.clone(), &notes);
    if case == Draft::IncorrectNotes {
        final_read["body"] = json!(format!("{notes} "));
    }
    calls.push(http_ok("releases/12", final_read));
    if case == Draft::IncorrectNotes {
        return expect_error(
            run_publisher(calls, bodies, &env),
            "different build origins",
        );
    }
    calls.extend([head(), patch("releases/12", record(false, all, &notes))]);
    bodies.push(json!({"draft":false}));
    run_publisher(calls, bodies, &env).map(|_| ())
}
pub(super) fn resume() -> Result<(), String> {
    draft(Draft::Missing)?;
    draft(Draft::InvalidAsset)
}
pub(super) fn notes() -> Result<(), String> {
    draft(Draft::RepairNotes)?;
    draft(Draft::IncorrectNotes)
}
