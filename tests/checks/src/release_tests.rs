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

const PREVIOUS: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn reference(commit: &str) -> Value {
    json!({"object":{"type":"commit","sha":commit}})
}

fn release(tag: &str) -> Value {
    json!({"tag_name":tag,"draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"})
}

fn explicit_complete() -> Result<(), String> {
    let tag = "v0.1.0";
    let result = observe_plan(
        vec![
            fixed_config(REPOSITORY, SHA, &release_config("0.1.0")),
            raw_get(
                REPOSITORY,
                &format!("compare/{SHA}...dev"),
                json!({"status":"ahead"}),
            ),
            raw_get(
                REPOSITORY,
                &format!("git/matching-refs/tags/{tag}"),
                json!([{"ref":format!("refs/tags/{tag}")}]),
            ),
            raw_get(REPOSITORY, &format!("releases/tags/{tag}"), release(tag)),
            raw_get(REPOSITORY, &format!("git/ref/tags/{tag}"), reference(SHA)),
            raw_get(
                REPOSITORY,
                &format!("compare/{SHA}...main"),
                json!({"status":"identical"}),
            ),
        ],
        push_event(),
        "workflow_run",
        SHA,
    )?;
    if result != json!({"mode":"complete","tag":tag,"sha":SHA}) {
        return Err(result.to_string());
    }
    Ok(())
}

fn rolling(floor: &str, relation: &str, pages: bool) -> Result<Value, String> {
    let config = json!({"kind":"copier","version":floor,"version_policy":"next_patch","check":{"file":"check.yml"}});
    let tag = "v0.1.0";
    let mut calls = vec![fixed_config(REPOSITORY, SHA, &config)];
    if pages {
        let history: Vec<_> = (0..100).map(|n| release(&format!("v0.0.{n}"))).collect();
        calls.push(raw_get(
            REPOSITORY,
            "releases?per_page=100&page=1",
            json!(history),
        ));
        calls.push(raw_get(
            REPOSITORY,
            "releases?per_page=100&page=2",
            json!([release(tag)]),
        ));
    } else {
        calls.push(raw_get(
            REPOSITORY,
            "releases?per_page=100&page=1",
            json!([release(tag)]),
        ));
    }
    calls.extend([
        raw_get(
            REPOSITORY,
            &format!("git/ref/tags/{tag}"),
            reference(PREVIOUS),
        ),
        raw_get(
            REPOSITORY,
            &format!("compare/{PREVIOUS}...main"),
            json!({"status":"ahead"}),
        ),
        raw_get(
            REPOSITORY,
            &format!("compare/{PREVIOUS}...{SHA}"),
            json!({"status":relation}),
        ),
    ]);
    if relation == "ahead" {
        let version = if floor == "2.0.0" { "2.0.0" } else { "0.1.1" };
        calls.push(raw_get(
            REPOSITORY,
            &format!("compare/{SHA}...dev"),
            json!({"status":"ahead"}),
        ));
        calls.push(raw_get(
            REPOSITORY,
            &format!("git/matching-refs/tags/v{version}"),
            json!([]),
        ));
    }
    observe_plan(calls, push_event(), "workflow_run", SHA)
}

fn rolling_version(pages: bool) -> Result<(), String> {
    for (floor, wanted) in [("0.1.0", "v0.1.1-alpha.15"), ("2.0.0", "v2.0.0-alpha.15")] {
        let result = rolling(floor, "ahead", pages)?;
        if result != json!({"mode":"preview","sha":SHA,"tag":wanted}) {
            return Err(result.to_string());
        }
    }
    Ok(())
}

fn released_candidate() -> Result<(), String> {
    for relation in ["identical", "behind"] {
        let result = rolling("0.1.0", relation, false)?;
        if result != json!({"mode":"complete","tag":"v0.1.0","sha":PREVIOUS}) {
            return Err(result.to_string());
        }
    }
    let error = rolling("0.1.0", "diverged", false).unwrap_err();
    if !error.contains("diverges") {
        return Err(error);
    }
    Ok(())
}

fn reject_rolling_binary() -> Result<(), String> {
    let mut config = release_config("0.1.0");
    config["version_policy"] = json!("next_patch");
    let error = observe_plan(
        vec![fixed_config(REPOSITORY, SHA, &config)],
        push_event(),
        "workflow_run",
        SHA,
    )
    .unwrap_err();
    if !error.contains("Copier") {
        return Err(error);
    }
    Ok(())
}

fn read_pages(repository: &str, tail: &str, rows: Value) -> Call {
    let mut call = raw_get(repository, tail, rows);
    call.args
        .splice(1..1, ["--paginate".into(), "--slurp".into()]);
    call
}

fn consumer_config(downstream: &str, workflow: &str) -> Value {
    json!({"kind":"copier","version":"0.1.0","check":{"file":"check.yml"},"consumer":{
        "repository":downstream,"branch":"dev","workflow":workflow,"pin":".chrono-harness/template-answers.yml","jobs":["copier"],"step":"render"
    }})
}

fn adopted_run() -> Value {
    serde_json::from_str(include_str!("../../fixtures/adoption-run.json"))
        .expect("registered GitHub adoption fixture")
}

fn dispatch_event() -> Value {
    json!({"repository":{"full_name":REPOSITORY},"ref":"refs/heads/dev"})
}

fn consumer_lookup(run: &Value, filtered: Value) -> Vec<Call> {
    let downstream = run["repository"]["full_name"].as_str().unwrap();
    let commit = run["head_sha"].as_str().unwrap();
    let workflow = "template-adoption.yml";
    vec![
        fixed_config(REPOSITORY, SHA, &consumer_config(downstream, workflow)),
        raw_get(downstream, "git/ref/heads/dev", reference(commit)),
        raw_get(
            downstream,
            &format!(
                "actions/workflows/{workflow}/runs?event=push&branch=dev&head_sha={commit}&status=success&per_page=1"
            ),
            json!({"workflow_runs":filtered}),
        ),
    ]
}

fn jobs(run: &Value, data: Value) -> Call {
    let downstream = run["repository"]["full_name"].as_str().unwrap();
    read_pages(
        downstream,
        &format!(
            "actions/runs/{}/attempts/{}/jobs?per_page=100",
            run["id"], run["run_attempt"]
        ),
        data,
    )
}

fn stopped_after_selected(mut calls: Vec<Call>, selected: &Value) -> Result<(), String> {
    let mut stop = jobs(selected, json!([]));
    stop.reply.exit = 73;
    calls.push(stop);
    let error = observe_plan(calls, dispatch_event(), "workflow_dispatch", SHA).unwrap_err();
    if !error.contains("73") {
        return Err(error);
    }
    Ok(())
}

fn filtered_success() -> Result<(), String> {
    let first = adopted_run();
    let mut older = first.clone();
    older["id"] = json!(23);
    older["run_attempt"] = json!(2);
    let calls = consumer_lookup(&first, json!([first, older]));
    stopped_after_selected(calls, &first)
}

fn fallback_success() -> Result<(), String> {
    let row = adopted_run();
    let downstream = row["repository"]["full_name"].as_str().unwrap();
    let commit = row["head_sha"].as_str().unwrap();
    let wrong: Vec<_> = [
        ("path", json!(".github/workflows/pr-adoption.yml")),
        ("event", json!("workflow_dispatch")),
        ("head_branch", json!("main")),
        ("head_sha", json!(PREVIOUS)),
        ("status", json!("in_progress")),
        ("conclusion", json!("failure")),
        ("repository", json!({"full_name":"other/repo"})),
        ("head_repository", json!({"full_name":"other/repo"})),
        ("head_repository", Value::Null),
    ]
    .into_iter()
    .map(|(key, value)| {
        let mut r = row.clone();
        r[key] = value;
        r
    })
    .collect();
    for matched in [false, true] {
        let mut calls = consumer_lookup(&row, json!([]));
        let last = if matched { json!([row]) } else { json!([]) };
        calls.push(read_pages(
            downstream,
            &format!("actions/runs?head_sha={commit}&per_page=100"),
            json!([{"workflow_runs":wrong},{"workflow_runs":last}]),
        ));
        if matched {
            stopped_after_selected(calls, &row)?;
        } else {
            let error =
                observe_plan(calls, dispatch_event(), "workflow_dispatch", SHA).unwrap_err();
            if !error.contains("no successful template-adoption.yml push") {
                return Err(error);
            }
        }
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
        "test_published_stable_finishes_the_plan" => explicit_complete(),
        "test_stable_semver_increments_and_host_can_plan_a_major" => rolling_version(false),
        "test_all_release_pages_reach_the_selector" => rolling_version(true),
        "test_previously_released_source_is_terminal" => released_candidate(),
        "test_source_plan_never_relabels_a_binary" => reject_rolling_binary(),
        "test_selects_first_success_from_the_filtered_fixed_workflow" => filtered_success(),
        "test_missing_workflow_result_uses_the_matching_repository_run" => fallback_success(),
        _ => Err(format!("unknown release test {name}")),
    }
}
