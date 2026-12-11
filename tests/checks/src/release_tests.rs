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
        _ => Err(format!("unknown release test {name}")),
    }
}
