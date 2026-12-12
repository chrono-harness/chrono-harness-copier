//! The Python unittest names select these cases. Only the GitHub CLI is replaced.
use chrono_host_release::publication::{Commands, Reply};
use chrono_host_release::verified_recipe::compatible_update::command_result;
use chrono_host_release::verified_recipe::compatible_update::host::{admit, classify};
use serde_json::{Value, json};

struct Api(Option<Result<Reply, String>>);
impl Commands for Api {
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        assert_eq!(program, "gh");
        assert_eq!(
            args,
            [
                "api",
                "repos/org/repo/commits/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            ]
        );
        self.0.take().expect("unexpected second API call")
    }

    fn body(&mut self, _: &Value) -> Result<String, String> {
        panic!("unexpected write request")
    }
}

fn output(pull: &Value, commit: &Value, update: &Value) -> Result<(), String> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let target = tmp.path().join("output");
    std::fs::write(&target, "prior=1\n").map_err(|e| e.to_string())?;
    let success = || {
        Ok(Reply {
            exit: 0,
            stdout: serde_json::to_vec(commit).unwrap(),
        })
    };
    let run = |data: &Value, response, allow_output: bool| {
        let mut api = Api(Some(response));
        let mut stdout = Vec::new();
        let result = classify(
            "org/repo",
            pull,
            data,
            &mut api,
            || {
                assert!(allow_output, "ineligible update looked up GITHUB_OUTPUT");
                Ok(target.clone())
            },
            &mut stdout,
        );
        assert!(api.0.is_none());
        result.map(|()| stdout)
    };
    assert!(run(&json!([update]), success(), true)?.is_empty());
    assert_eq!(run(&json!([]),success(),false)?,b"::notice::Leave this update open for agent review. Check the signed commit, versions and changed files.\n");
    let failure = run(
        &json!([]),
        Ok(Reply {
            exit: 22,
            stdout: vec![],
        }),
        false,
    );
    assert_eq!(
        command_result(failure.map(drop)),
        (1, Some("gh api exited with status 22".into()))
    );
    let timeout = run(&json!([update]), Err("timeout".into()), false);
    assert_eq!(
        command_result(timeout.map(drop)),
        (1, Some("timeout".into()))
    );
    assert_eq!(std::fs::read(target).unwrap(), b"prior=1\neligible=true\n");
    Ok(())
}

fn samples(data: &Value) {
    for sample in data["target_branch_samples"].as_array().unwrap() {
        let mut pull = data["pull"].clone();
        let mut commit = data["commit"].clone();
        let update = &sample["update"];
        let paths = sample["paths"].as_array().unwrap();
        pull["head"] = json!({"ref":sample["ref"],"sha":sample["sha"]});
        pull["changed_files"] = json!(paths.len());
        commit["sha"] = sample["sha"].clone();
        commit["commit"]["message"] = sample["message"].clone();
        commit["files"] = Value::Array(
            paths
                .iter()
                .map(|p| json!({"filename":p,"status":"modified"}))
                .collect(),
        );
        assert!(admit(&pull, &commit, &json!([update])));
        for (key, value) in [
            ("targetBranch", "main"),
            ("directory", "/other/dev"),
            ("directory", "/dev"),
            ("directory", "/api/extra/dev"),
        ] {
            let mut bad = update.clone();
            bad[key] = json!(value);
            assert!(!admit(&pull, &commit, &json!([bad])), "{key}={value}");
        }
        let mut wrong = pull.clone();
        wrong["base"]["ref"] = json!("main");
        assert!(!admit(&wrong, &commit, &json!([update])));
        commit["files"][0]["filename"] = json!(format!(
            "{}/unexpected.json",
            update["directory"].as_str().unwrap()
        ));
        assert!(!admit(&pull, &commit, &json!([update])));
    }
}

pub fn run(name: &str) -> Result<(), String> {
    let data: Value = serde_json::from_str(include_str!("../../fixtures/compatible-update.json"))
        .map_err(|e| e.to_string())?;
    let mut pull = data["pull"].clone();
    let mut commit = data["commit"].clone();
    let mut update = data["update"].clone();
    let valid = |p: &Value, c: &Value, u: &Value| admit(p, c, &json!([u]));
    match name {
        "test_only_an_admitted_head_produces_a_job_output" => output(&pull, &commit, &update)?,
        "test_signed_cargo_minor_and_npm_patch" => {
            assert!(valid(&pull, &commit, &update));
            pull["head"]["ref"] = json!("dependabot/npm_and_yarn/api/example-1.2.4");
            commit["files"][0]["filename"] = json!("api/package.json");
            commit["files"][1]["filename"] = json!("api/package-lock.json");
            commit["commit"]["message"] = json!(
                commit["commit"]["message"]
                    .as_str()
                    .unwrap()
                    .replace("1.3.0", "1.2.4")
                    .replace("semver-minor", "semver-patch")
            );
            update["packageEcosystem"] = json!("npm_and_yarn");
            update["newVersion"] = json!("1.2.4");
            update["updateType"] = json!("version-update:semver-patch");
            assert!(valid(&pull, &commit, &update));
        }
        "test_explicit_target_branch_is_not_a_manifest_subdirectory" => samples(&data),
        "test_mixed_directories_or_unrelated_ref_are_rejected" => {
            update["directory"] = json!("/api/dev");
            assert!(!valid(&pull, &commit, &update));
            pull["head"]["ref"] = json!("dependabot/cargo/api/dev/example-1.3.0");
            commit["files"][1]["filename"] = json!("api/dev/Cargo.lock");
            assert!(!valid(&pull, &commit, &update));
        }
        "test_unknown_grouped_and_risky_updates_are_left_open" => {
            let mut other = update.clone();
            other["newVersion"] = json!("2.0.0");
            for group in [json!([]), json!([update, other]), json!([{}])] {
                assert!(!admit(&pull, &commit, &group));
            }
            for (key, value) in [
                ("dependencyGroup", json!("runtime")),
                ("maintainerChanges", json!(true)),
                ("packageEcosystem", json!("github_actions")),
                ("updateType", json!("version-update:semver-major")),
            ] {
                let mut bad = update.clone();
                bad[key] = value;
                assert!(!valid(&pull, &commit, &bad));
            }
        }
        "test_versions_require_stable_forward_compatible_changes" => {
            for (old, new) in [
                ("0.20.0", "0.21.0"),
                ("0.10.0", "0.12.2"),
                ("1.0.0", "2.0.0"),
                ("1.2.0", "1.3.0-beta"),
                ("1.2.3", "1.1.0"),
                ("1.2.3", "1.2.3"),
                ("v1", "v2"),
                ("", ""),
            ] {
                update["prevVersion"] = json!(old);
                update["newVersion"] = json!(new);
                commit["commit"]["message"] = json!(
                    data["commit"]["commit"]["message"]
                        .as_str()
                        .unwrap()
                        .replace("1.2.3", old)
                        .replace("1.3.0", new)
                );
                assert!(!valid(&pull, &commit, &update), "{old} -> {new}");
            }
        }
        "test_rejects_stale_or_unsigned_evidence_and_non_manifest_changes" => {
            for (key, value) in [
                ("sha", json!("b".repeat(40))),
                ("author", Value::Null),
                ("commit", json!({"verification":{"verified":false}})),
                ("files", json!([commit["files"][0]])),
            ] {
                let mut bad = commit.clone();
                bad[key] = value;
                assert!(!valid(&pull, &bad, &update));
            }
            let mut bad = pull.clone();
            bad["commits"] = json!(2);
            assert!(!valid(&bad, &commit, &update));
            commit["files"][1]["filename"] = json!(".github/workflows/check.yml");
            assert!(!valid(&pull, &commit, &update));
        }
        _ => return Err(format!("unknown compatible update case {name}")),
    }
    Ok(())
}
