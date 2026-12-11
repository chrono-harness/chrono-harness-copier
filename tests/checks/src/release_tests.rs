//! Release contract cases run by the original Python unittest command.
use chrono_host_release::publication::{Commands, Reply};
use chrono_host_release::verified_recipe::template_publish::host::{Env, Github, publish_script};
use serde_json::{Value, json};
use std::collections::VecDeque;

const REPOSITORY: &str = "chrono-harness/chrono-harness-pr";
const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Call {
    args: Vec<String>,
    reply: Reply,
}

struct GitHub {
    expected: VecDeque<Call>,
}

impl Commands for GitHub {
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let call = self
            .expected
            .pop_front()
            .ok_or_else(|| format!("unexpected {program} {args:?}"))?;
        if program != "gh" || args != call.args {
            return Err(format!(
                "expected gh {:?}, received {program} {args:?}",
                call.args
            ));
        }
        Ok(call.reply)
    }

    fn body(&mut self, value: &Value) -> Result<String, String> {
        Err(format!("unexpected GitHub write {value}"))
    }
}

fn api(tail: &str, status: u16, reason: &str, body: Value) -> Call {
    Call {
        args: vec![
            "api".into(),
            "--method".into(),
            "GET".into(),
            format!("repos/{REPOSITORY}/{tail}"),
            "--include".into(),
        ],
        reply: Reply {
            exit: i32::from(status >= 400),
            stdout: format!("HTTP/2.0 {status} {reason}\r\n\r\n{body}").into_bytes(),
        },
    }
}

fn publication_errors() -> Result<(), String> {
    let output = tempfile::tempdir().map_err(|error| error.to_string())?;
    let env = Env([
        ("MODE".to_owned(), "stable".to_owned()),
        ("TAG".to_owned(), "v0.1.0".to_owned()),
        ("SOURCE_SHA".to_owned(), SHA.to_owned()),
        ("DIST".to_owned(), output.path().display().to_string()),
    ]
    .into_iter()
    .collect());
    let config = Call {
        args: vec![
            "api".into(),
            format!("repos/{REPOSITORY}/contents/.chrono-harness/release.json?ref={SHA}"),
        ],
        reply: Reply {
            exit: 0,
            stdout: br#"{"content":"eyJraW5kIjoiY29waWVyIn0="}"#.to_vec(),
        },
    };
    let mut commands = GitHub {
        expected: VecDeque::from([
            config,
            api(
                "releases/tags/v0.1.0",
                404,
                "Not Found",
                json!({"message":"Not Found"}),
            ),
            api(
                "releases?per_page=100&page=1",
                422,
                "Unprocessable Entity",
                json!({"errors":[{"message":"tag rejected"}],"message":"Validation Failed"}),
            ),
        ]),
    };
    let result = publish_script(
        &mut Github {
            commands: &mut commands,
            repo: REPOSITORY,
        },
        &env,
        true,
    );
    let actual = result
        .expect_err("the second request must be rejected")
        .to_string();
    let expected = concat!(
        "urllib.error.HTTPError: HTTP Error 422: Unprocessable Entity ",
        "(GET releases?per_page=100&page=1): ",
        r#"'{"errors":[{"message":"tag rejected"}],"message":"Validation Failed"}'"#
    );
    if actual != expected || !commands.expected.is_empty() {
        return Err(format!(
            "expected {expected}; got {actual}; {} unconsumed requests",
            commands.expected.len()
        ));
    }
    Ok(())
}

fn raw_get(repository: &str, tail: &str, value: Value) -> Call {
    Call {
        args: vec!["api".into(), format!("repos/{repository}/{tail}")],
        reply: Reply {
            exit: 0,
            stdout: value.to_string().into_bytes(),
        },
    }
}

fn release_config(version: &str) -> Value {
    json!({"kind":"binary","check":{"file":"check.yml"},"version":version,"binary":"chrono-pr"})
}

fn fixed_config(repository: &str, commit: &str, config: &Value) -> Call {
    use base64::{Engine, engine::general_purpose::STANDARD};
    raw_get(
        repository,
        &format!("contents/.chrono-harness/release.json?ref={commit}"),
        json!({"content":STANDARD.encode(config.to_string())}),
    )
}

fn push_event() -> Value {
    json!({"repository":{"full_name":REPOSITORY},"workflow_run":{
        "repository":{"full_name":REPOSITORY},"head_repository":{"full_name":REPOSITORY},
        "path":".github/workflows/check.yml","event":"push","status":"completed","conclusion":"success",
        "head_sha":SHA,"head_branch":"dev","run_number":15
    }})
}

fn observe_plan(
    calls: Vec<Call>,
    event: Value,
    kind: &str,
    workflow_revision: &str,
) -> Result<Value, String> {
    use chrono_host_release::verified_recipe::template_plan::host::Github as Planner;
    let mut commands = GitHub {
        expected: calls.into(),
    };
    let result = Planner {
        commands: &mut commands,
    }
    .plan_script(REPOSITORY, &event, kind, workflow_revision);
    if !commands.expected.is_empty() {
        return Err(format!(
            "{} expected requests were skipped; error {:?}",
            commands.expected.len(),
            result.as_ref().err()
        ));
    }
    let plan = result.map_err(|error| error.to_string())?;
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut stdout = Vec::new();
    plan.write(&mut stdout, &temp.path().join("outputs"))?;
    serde_json::from_slice(&stdout).map_err(|error| error.to_string())
}

fn preview(version: &str, workflow_revision: &str) -> Result<(), String> {
    let calls = vec![
        fixed_config(REPOSITORY, SHA, &release_config(version)),
        raw_get(
            REPOSITORY,
            &format!("compare/{SHA}...dev"),
            json!({"status":"identical"}),
        ),
        raw_get(
            REPOSITORY,
            &format!("git/matching-refs/tags/v{version}"),
            json!([]),
        ),
    ];
    let actual = observe_plan(calls, push_event(), "workflow_run", workflow_revision)?;
    let wanted = json!({"mode":"preview","sha":SHA,"tag":format!("v{version}-alpha.15")});
    if actual != wanted {
        return Err(format!("expected {wanted}; got {actual}"));
    }
    Ok(())
}

fn late_check() -> Result<(), String> {
    preview("0.1.3", "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")?;
    let mut event = push_event();
    event["workflow_run"]["head_sha"] = json!("dev");
    let error = observe_plan(vec![], event, "workflow_run", SHA).unwrap_err();
    if !error.contains("commit SHA") {
        return Err(error);
    }
    Ok(())
}

fn wrong_preview() -> Result<(), String> {
    preview("0.1.0", SHA)?;
    let config = release_config("0.1.0");
    let mut event = push_event();
    event["workflow_run"]["conclusion"] = json!("failure");
    let rejected = observe_plan(
        vec![fixed_config(REPOSITORY, SHA, &config)],
        event,
        "workflow_run",
        SHA,
    )
    .unwrap_err();
    if !rejected.contains("unexpected GitHub run for .github/workflows/check.yml on dev") {
        return Err(rejected);
    }
    let diverged = observe_plan(
        vec![
            fixed_config(REPOSITORY, SHA, &config),
            raw_get(
                REPOSITORY,
                &format!("compare/{SHA}...dev"),
                json!({"status":"diverged"}),
            ),
        ],
        push_event(),
        "workflow_run",
        SHA,
    )
    .unwrap_err();
    if !diverged.contains("does not contain") {
        return Err(diverged);
    }
    Ok(())
}

fn reject_event_before_configuration() -> Result<(), String> {
    use chrono_host_release::verified_recipe::template_plan::host::Github as Planner;
    let cases = [
        (
            "workflow_run",
            json!({"repository":{"full_name":"other/repo"},"workflow_run":{"head_branch":"dev"}}),
            "wrong event repository",
        ),
        (
            "workflow_run",
            json!({"repository":{"full_name":REPOSITORY},"workflow_run":{"head_branch":"topic"}}),
            "unsupported release branch",
        ),
        (
            "workflow_dispatch",
            json!({"repository":{"full_name":REPOSITORY},"ref":"refs/heads/main"}),
            "dispatch from dev",
        ),
    ];
    for (name, event, expected) in cases {
        let mut commands = GitHub {
            expected: VecDeque::new(),
        };
        let result = Planner {
            commands: &mut commands,
        }
        .plan_script(REPOSITORY, &event, name, SHA);
        let error = result
            .err()
            .ok_or_else(|| format!("accepted {event}"))?
            .to_string();
        if !error.contains(expected) {
            return Err(format!("expected {expected}; received {error}"));
        }
    }
    Ok(())
}

pub fn run(name: &str) -> Result<(), String> {
    match name {
        "test_request_preserves_github_error_details_and_optional_404" => publication_errors(),
        "test_rejected_event_stops_before_reading_release_config" => {
            reject_event_before_configuration()
        }
        "test_late_check_uses_the_version_from_its_checked_source" => late_check(),
        "test_preview_rejects_wrong_events" => wrong_preview(),
        _ => Err(format!("unknown release test {name}")),
    }
}
