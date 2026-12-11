//! Release contract cases run by the original Python unittest command.
mod binaries;
mod landings;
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
    observe_repo(REPOSITORY, calls, event, kind, workflow_revision)
}

fn observe_repo(
    repo: &str,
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
    .plan_script(repo, &event, kind, workflow_revision);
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

fn missing_adoption() -> Result<(), String> {
    let run = adopted_run();
    let mut calls = consumer_lookup(&run, json!([]));
    calls.push(read_pages(
        run["repository"]["full_name"].as_str().unwrap(),
        &format!(
            "actions/runs?head_sha={}&per_page=100",
            run["head_sha"].as_str().unwrap()
        ),
        json!([{"workflow_runs":[]}]),
    ));
    expect_error(
        observe_plan(calls, dispatch_event(), "workflow_dispatch", SHA),
        "no successful",
    )
}

fn expect_error<T>(result: Result<T, String>, message: &str) -> Result<(), String> {
    match result {
        Err(err) if err.contains(message) => Ok(()),
        Err(err) => Err(format!("expected {message}, got {err}")),
        Ok(_) => Err(format!("expected failure: {message}")),
    }
}

fn exercise_job(name: &str, commit: &str, step: &str, result: &str) -> Value {
    json!({"name":name,"conclusion":"success","head_sha":commit,"steps":[{"name":step,"conclusion":result}]})
}

fn both_platform_jobs() -> Result<(), String> {
    let run = adopted_run();
    let downstream = run["repository"]["full_name"].as_str().unwrap();
    let commit = run["head_sha"].as_str().unwrap();
    let mut settings = consumer_config(downstream, "template-adoption.yml");
    settings["consumer"]["jobs"] = json!(["mac", "linux"]);
    settings["consumer"]["step"] = json!("exercise");
    let mac = exercise_job("mac", commit, "exercise", "success");
    for (linux, expected) in [
        (exercise_job("linux", commit, "exercise", "success"), "71"),
        (
            exercise_job("linux", commit, "exercise", "skipped"),
            "missing exercised product",
        ),
        (
            exercise_job("linux", PREVIOUS, "exercise", "success"),
            "missing exercised product",
        ),
        (
            exercise_job("windows", commit, "exercise", "success"),
            "missing successful consumer",
        ),
    ] {
        let mut calls = consumer_lookup(&run, json!([run]));
        calls[0] = fixed_config(REPOSITORY, SHA, &settings);
        calls.push(jobs(&run, json!([{"jobs":[mac]},{"jobs":[linux]}])));
        if expected == "71" {
            let mut read = raw_get(
                downstream,
                &format!("contents/.chrono-harness/template-answers.yml?ref={commit}"),
                Value::Null,
            );
            read.reply.exit = 71;
            calls.push(read);
        }
        expect_error(
            observe_plan(calls, dispatch_event(), "workflow_dispatch", SHA),
            expected,
        )?;
    }
    Ok(())
}

fn binary_downloads() -> Result<(), String> {
    use chrono_host_release::template_run;
    let tag = "v0.1.0-alpha.15";
    let digest = format!("sha256:{}", "c".repeat(64));
    let mut tool = json!({"bin":"chrono-pr","version":"0.1.0-alpha.15","platforms":{}});
    let mut checks = json!({});
    for (platform, suffix) in [
        ("linux-x64", "linux-x86_64"),
        ("macos-arm64", "macos-aarch64"),
    ] {
        let name = format!("chrono-pr-{suffix}");
        tool["platforms"][platform] = json!({"url":format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}"),"checksum":digest});
        checks[&name] = json!(digest);
    }
    let pin = |manifest: Value| {
        template_run::consumer_pin(json!({"kind":"binary","repository":REPOSITORY,"binary":"chrono-pr","version":"0.1.0","tool":manifest}).to_string().as_bytes())
    };
    let observed = pin(tool.clone())?;
    if observed != json!([tag, checks]) {
        return Err(format!("unexpected download pins {observed}"));
    }
    for platform in ["linux-x64", "macos-arm64"] {
        let mut bad = tool.clone();
        bad["platforms"][platform]["url"] = json!(format!(
            "{}other",
            bad["platforms"][platform]["url"].as_str().unwrap()
        ));
        if pin(bad).is_ok() {
            return Err(format!("accepted wrong {platform} release URL"));
        }
    }
    checks["SHA256SUMS"] = Value::Null;
    let assets: Vec<_> = checks
        .as_object()
        .unwrap()
        .keys()
        .map(|name| json!({"name":name,"state":"uploaded","digest":digest}))
        .collect();
    let mut published = json!({"tag_name":tag,"prerelease":true,"draft":false,"assets":assets});
    let check = |observed: &Value| {
        template_run::release(
            json!({"release":observed,"tag":tag,"draft":false,"prerelease":true,"assets":checks})
                .to_string()
                .as_bytes(),
        )
    };
    check(&published)?;
    published["assets"].as_array_mut().unwrap().pop();
    expect_error(check(&published), "release assets differ")
}

const TAG: &str = "v0.1.0-alpha.15";

#[derive(Clone, Copy, PartialEq)]
enum Adoption {
    Accepted,
    ChangedConfig,
    WrongTemplate,
    WrongTag,
    Skipped,
    Draft,
    OtherMain,
}

fn promote(case: Adoption, rolling: bool) -> Result<Value, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let run = adopted_run();
    let downstream = run["repository"]["full_name"].as_str().unwrap();
    let commit = run["head_sha"].as_str().unwrap();
    let mut calls = consumer_lookup(&run, json!([run]));
    let mut cfg = consumer_config(downstream, "template-adoption.yml");
    if rolling {
        cfg["version_policy"] = json!("next_patch");
        calls[0] = fixed_config(REPOSITORY, SHA, &cfg);
        calls.splice(
            1..1,
            [
                raw_get(
                    REPOSITORY,
                    "releases?per_page=100&page=1",
                    json!([release("v0.1.0")]),
                ),
                raw_get(REPOSITORY, "git/ref/tags/v0.1.0", reference(PREVIOUS)),
                raw_get(
                    REPOSITORY,
                    &format!("compare/{PREVIOUS}...main"),
                    json!({"status":"ahead"}),
                ),
            ],
        );
    }
    let step = if case == Adoption::Skipped {
        "skipped"
    } else {
        "success"
    };
    calls.push(jobs(
        &run,
        json!([{"jobs":[exercise_job("copier",commit,"render",step)]}]),
    ));
    let tag = match (rolling, case == Adoption::WrongTag) {
        (false, false) => TAG,
        (false, true) => "v0.1.0-alpha.14",
        (true, false) => "v0.1.1-alpha.15",
        (true, true) => "v0.1.1-alpha.14",
    };
    let mut event = dispatch_event();
    let mut kind = "workflow_dispatch";
    if case == Adoption::OtherMain {
        event = push_event();
        event["workflow_run"]["head_branch"] = json!("main");
        kind = "workflow_run";
    }
    let selected = if case == Adoption::OtherMain {
        PREVIOUS
    } else {
        SHA
    };
    if case != Adoption::Skipped {
        let template = if case == Adoption::WrongTemplate {
            "other/repo"
        } else {
            REPOSITORY
        };
        calls.push(raw_get(downstream,&format!("contents/.chrono-harness/template-answers.yml?ref={commit}"),
            json!({"content":STANDARD.encode(format!("_src_path: gh:{template}\n_commit: {tag}\n"))})));
    }
    if !matches!(case, Adoption::Skipped | Adoption::WrongTemplate) {
        calls.push(raw_get(
            REPOSITORY,
            &format!("git/ref/tags/{tag}"),
            reference(selected),
        ));
        if rolling {
            calls.push(raw_get(
                REPOSITORY,
                &format!("compare/{PREVIOUS}...{selected}"),
                json!({"status":"ahead"}),
            ));
        }
        if case != Adoption::OtherMain {
            if case == Adoption::ChangedConfig {
                cfg["version"] = json!("9.9.9");
            }
            calls.push(fixed_config(REPOSITORY, selected, &cfg));
        }
    }
    if !matches!(
        case,
        Adoption::Skipped | Adoption::WrongTemplate | Adoption::ChangedConfig
    ) {
        let mut origin = push_event()["workflow_run"].clone();
        origin["head_sha"] = json!(selected);
        calls.push(raw_get(REPOSITORY,&format!("actions/workflows/check.yml/runs?event=push&branch=dev&head_sha={selected}&status=success&per_page=1"),
            json!({"workflow_runs":[origin]})));
        for tail in [
            format!("compare/{selected}...dev"),
            format!("compare/main...{selected}"),
        ] {
            calls.push(raw_get(REPOSITORY, &tail, json!({"status":"ahead"})));
        }
        if !matches!(case, Adoption::OtherMain | Adoption::WrongTag) {
            calls.push(raw_get(REPOSITORY,&format!("releases/tags/{tag}"),json!({"tag_name":tag,"draft":case==Adoption::Draft,"prerelease":true,"assets":if case==Adoption::Draft {json!([{"state":"starter"}])}else{json!([])}})));
        }
    }
    observe_plan(calls, event, kind, SHA)
}

fn accepted_source(rolling: bool) -> Result<(), String> {
    let outcome = promote(Adoption::Accepted, rolling)?;
    let run = adopted_run();
    let expected = json!({"mode":"stable","tag":if rolling{"v0.1.1"}else{"v0.1.0"},"sha":SHA,"preview":if rolling{"v0.1.1-alpha.15"}else{TAG},"consumer":run["repository"]["full_name"],"adopted":run["head_sha"],"proof":run["html_url"]});
    if outcome != expected {
        return Err(format!("expected {expected}; got {outcome}"));
    }
    Ok(())
}

fn incorrect_adoption(rolling: bool) -> Result<(), String> {
    for (case, diagnostic) in [
        (Adoption::Skipped, "missing exercised"),
        (Adoption::WrongTemplate, "another template"),
        (Adoption::WrongTag, "verified dev run"),
    ] {
        expect_error(promote(case, rolling), diagnostic)?;
    }
    Ok(())
}

fn http_ok(tail: &str, data: Value) -> Call {
    api(tail, 200, "OK", data)
}

type Digests = std::collections::BTreeMap<String, String>;
fn origin_inputs(
    linux_attempt: u64,
    wrong_workflow: bool,
    temp: &std::path::Path,
    changed: Option<&str>,
) -> Result<(Vec<Call>, Env, Digests), String> {
    use sha2::{Digest, Sha256};
    let sha256 = |data: &[u8]| {
        Sha256::digest(data)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    use std::collections::{BTreeMap, BTreeSet};
    let mut check = push_event()["workflow_run"].clone();
    check["id"] = json!(5);
    check["run_attempt"] = json!(2);
    let mut calls = vec![http_ok("actions/runs/5/attempts/2", check)];
    let mut receipts = json!({});
    let mut digests = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (key, platform, attempt, id) in [
        ("macos", "macos-aarch64", 2, 32),
        ("linux", "linux-x86_64", linux_attempt, 31),
    ] {
        let name = format!("chrono-pr-{platform}");
        let submitted = if changed == Some(name.as_str()) {
            format!("{name}!")
        } else {
            name.clone()
        };
        let file = sha256(submitted.as_bytes());
        let archive = sha256(format!("{name}.zip").as_bytes());
        receipts[key]=json!(json!({"id":id.to_string(),"run":"20","attempt":attempt.to_string(),"file":file,"archive":archive}).to_string());
        digests.insert(name, file);
        if seen.insert(attempt) {
            let path = format!("actions/runs/20/attempts/{attempt}");
            let mut run = push_event()["workflow_run"].clone();
            run["id"] = json!(20);
            run["run_attempt"] = json!(attempt);
            run["event"] = json!("workflow_run");
            run["head_sha"] = json!(PREVIOUS);
            run["path"] = json!(if wrong_workflow {
                ".github/workflows/other.yml"
            } else {
                ".github/workflows/release.yml"
            });
            calls.push(http_ok(&path, run));
            let mut jobs = vec![];
            for (suffix, job_attempt, job_id) in [
                ("macos-aarch64", 2, 42),
                ("linux-x86_64", linux_attempt, 41),
            ] {
                if job_attempt == attempt {
                    jobs.push(json!({"name":format!("Build {suffix}"),"id":job_id,"run_id":20,"run_attempt":attempt,"head_sha":PREVIOUS,
                    "conclusion":"success","steps":[{"name":"Build and exercise the release binary","conclusion":"success"},{"name":"Upload the exercised binary","conclusion":"success"}]}));
                }
            }
            let first = vec![json!({"name":"other"}); 100];
            calls.push(read_pages(
                REPOSITORY,
                &format!("{path}/jobs?per_page=100"),
                json!([{"jobs":first},{"jobs":jobs}]),
            ));
        }
        calls.push(http_ok(&format!("actions/artifacts/{id}"), json!({"id":id,"name":format!("{platform}-{SHA}-{attempt}"),
            "expired":false,"size_in_bytes":128,"digest":format!("sha256:{archive}"),"workflow_run":{"id":20,"head_sha":PREVIOUS}})));
    }
    let event = temp.join("event.json");
    std::fs::write(&event, br#"{"workflow_run":{"id":5,"run_attempt":2}}"#)
        .map_err(|e| e.to_string())?;
    let env = Env(BTreeMap::from([
        ("GITHUB_EVENT_PATH".into(), event.display().to_string()),
        ("GITHUB_RUN_ID".into(), "20".into()),
        ("GITHUB_RUN_ATTEMPT".into(), "2".into()),
        ("GITHUB_SHA".into(), PREVIOUS.into()),
        ("BUILD_RECEIPTS".into(), receipts.to_string()),
    ]));
    Ok((calls, env, digests))
}

fn binary_origins(linux_attempt: u64, wrong_workflow: bool) -> Result<Value, String> {
    use chrono_host_release::verified_recipe::template_publish::host::origins;
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let (calls, env, digests) = origin_inputs(linux_attempt, wrong_workflow, temp.path(), None)?;
    let mut mock = GitHub {
        expected: calls.into(),
    };
    let observed = origins(
        &mut Github {
            commands: &mut mock,
            repo: REPOSITORY,
        },
        &env,
        &release_config("0.1.0"),
        SHA,
        "chrono-pr",
        &digests,
    );
    if !mock.expected.is_empty() {
        return Err(format!(
            "skipped {} original reads: {observed:?}",
            mock.expected.len()
        ));
    }
    observed
}

fn provenance() -> Result<(), String> {
    for attempt in [1, 2] {
        let result = binary_origins(attempt, false)?;
        if result["source"] != SHA
            || result["check"] != json!({"run":5,"attempt":2})
            || result["builds"]["chrono-pr-linux-x86_64"]["attempt"] != attempt
            || result["builds"]["chrono-pr-macos-aarch64"]["job"] != 42
            || result["builds"]["chrono-pr-linux-x86_64"]["job"] != 41
        {
            return Err(format!("wrong binary origin {result}"));
        }
    }
    Ok(())
}
fn named_ref(name: &str, commit: &str) -> Value {
    json!({"ref":format!("refs/{name}"),"object":{"type":"commit","sha":commit}})
}

fn publisher_env(temp: &std::path::Path, mode: &str, tag: &str) -> Env {
    Env([
        ("MODE", mode),
        ("TAG", tag),
        ("SOURCE_SHA", SHA),
        ("DIST", temp.to_str().unwrap()),
        ("PREVIEW", TAG),
        ("PROOF", "checked"),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect())
}

struct Publisher {
    expected: VecDeque<Call>,
    bodies: VecDeque<Value>,
    download: Option<std::path::PathBuf>,
}
impl Commands for Publisher {
    fn execute(&mut self, command: &str, args: &[String]) -> Result<Reply, String> {
        let call = self
            .expected
            .pop_front()
            .ok_or_else(|| format!("unexpected {command} {args:?}"))?;
        if call.args == ["release", "download"] {
            if command != "gh"
                || args.len() != 7
                || args[..4] != ["release", "download", TAG, "--dir"]
                || args[5..] != ["--repo", REPOSITORY]
            {
                return Err(format!("unexpected download {args:?}"));
            }
            let dir = self.download.as_ref().ok_or("undeclared download")?;
            for name in [
                "chrono-pr-macos-aarch64",
                "chrono-pr-linux-x86_64",
                "SHA256SUMS",
            ] {
                std::fs::copy(dir.join(name), std::path::Path::new(&args[4]).join(name))
                    .map_err(|e| e.to_string())?;
            }
            return Ok(call.reply);
        }
        if command != "gh" || call.args != args {
            return Err(format!(
                "expected gh {:?}; received {command} {args:?}",
                call.args
            ));
        }
        Ok(call.reply)
    }
    fn body(&mut self, value: &Value) -> Result<String, String> {
        let expected = self
            .bodies
            .pop_front()
            .ok_or_else(|| format!("unexpected write {value}"))?;
        if &expected != value {
            return Err(format!("expected {expected}; received {value}"));
        }
        Ok("request.json".into())
    }
}
fn run_publisher(
    calls: Vec<Call>,
    bodies: Vec<Value>,
    env: &Env,
) -> Result<Option<String>, String> {
    run_with_download(calls, bodies, env, None)
}
fn run_with_download(
    calls: Vec<Call>,
    bodies: Vec<Value>,
    env: &Env,
    download: Option<std::path::PathBuf>,
) -> Result<Option<String>, String> {
    let mut publisher = Publisher {
        expected: calls.into(),
        bodies: bodies.into(),
        download,
    };
    let result = publish_script(
        &mut Github {
            repo: REPOSITORY,
            commands: &mut publisher,
        },
        env,
        true,
    );
    if !publisher.expected.is_empty() || !publisher.bodies.is_empty() {
        return Err(format!(
            "{} requests and {} writes skipped: {result:?}",
            publisher.expected.len(),
            publisher.bodies.len()
        ));
    }
    result.map_err(|e| e.to_string())
}
fn patch(tail: &str, value: Value) -> Call {
    let mut call = http_ok(tail, value);
    call.args[2] = "PATCH".into();
    call.args.extend(["--input".into(), "request.json".into()]);
    call
}

fn repeated_landing() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut env = publisher_env(temp.path(), "preview", "v1.2.3-alpha.20");
    env.0
        .insert("LANDING".into(), json!({"sha":SHA}).to_string());
    let old = "v1.2.3-alpha.17";
    for (commit, public) in [(SHA, true), (SHA, false), (PREVIOUS, true)] {
        let mut calls = vec![
            fixed_config(REPOSITORY, SHA, &json!({"kind":"copier"})),
            http_ok(
                "git/matching-refs/tags/v1.2.3-alpha.",
                json!([named_ref(&format!("tags/{old}"), commit)]),
            ),
        ];
        if commit == SHA {
            calls.push(if public {
                http_ok(
                    &format!("releases/tags/{old}"),
                    json!({"tag_name":old,"draft":false,"prerelease":true,"assets":[]}),
                )
            } else {
                api(
                    &format!("releases/tags/{old}"),
                    404,
                    "Not Found",
                    Value::Null,
                )
            });
        } else {
            calls.push(api(
                "releases/tags/v1.2.3-alpha.20",
                422,
                "Unprocessable Entity",
                json!({"message":"new release requested"}),
            ));
        }
        let result = run_publisher(calls, vec![], &env);
        if commit != SHA {
            expect_error(result, "new release requested")?
        } else if !public {
            expect_error(result, "unfinished preview")?
        } else if result?
            != Some(format!(
                "Dependency landing {SHA} already has preview {old}"
            ))
        {
            return Err("the public sibling was not recovered".into());
        }
    }
    Ok(())
}

fn checked_main(next: &str, before: &str, returned: &str, paginated: bool) -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let stable = "v0.1.0";
    let env = publisher_env(temp.path(), "stable", stable);
    let draft = json!({"id":455959087,"tag_name":stable,"target_commitish":SHA,"draft":true,"prerelease":false,"assets":[]});
    let old_release = json!({"id":11,"tag_name":TAG,"draft":false,"prerelease":true,"assets":[]});
    let tag_ref = || http_ok("git/ref/tags/v0.1.0", named_ref("tags/v0.1.0", SHA));
    let draft_response = || http_ok("releases/455959087", draft.clone());
    let mut calls = vec![fixed_config(REPOSITORY, SHA, &json!({"kind":"copier"}))];
    let mut bodies = vec![];
    if paginated {
        calls.push(api("releases/tags/v0.1.0", 404, "Not Found", Value::Null));
        calls.push(http_ok(
            "releases?per_page=100&page=1",
            json!(vec![json!({"tag_name":"other"}); 100]),
        ));
        calls.push(http_ok("releases?per_page=100&page=2", json!([draft])));
    } else {
        calls.push(http_ok("releases/tags/v0.1.0", draft.clone()));
    }
    calls.extend([
        http_ok(
            &format!("git/ref/tags/{TAG}"),
            named_ref(&format!("tags/{TAG}"), SHA),
        ),
        http_ok(&format!("releases/tags/{TAG}"), old_release),
        tag_ref(),
        tag_ref(),
        draft_response(),
        tag_ref(),
        draft_response(),
        tag_ref(),
        http_ok("git/ref/heads/main", named_ref("heads/main", before)),
    ]);
    if before != SHA {
        calls.push(patch("git/refs/heads/main", named_ref(returned, next)));
        bodies.push(json!({"sha":SHA,"force":false}));
    }
    let passes = before == SHA || (returned == "heads/main" && next == SHA);
    if passes {
        let mut published = draft;
        published["draft"] = json!(false);
        calls.push(patch("releases/455959087", published));
        bodies.push(json!({"draft":false}));
    }
    let result = run_publisher(calls, bodies, &env);
    if passes {
        result.map(|_| ())
    } else {
        expect_error(result, "ref")
    }
}

fn main_writes() -> Result<(), String> {
    checked_main(SHA, PREVIOUS, "heads/unrelated", false)?;
    checked_main(SHA, PREVIOUS, "heads/main", false)?;
    checked_main(SHA, SHA, "heads/main", false)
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

pub const CASES: &str = include_str!("../../fixtures/release-cases.txt");

pub fn run(id: &str) -> Result<(), String> {
    let (class, name) = id
        .split_once('.')
        .ok_or_else(|| format!("missing release case class in {id}"))?;
    if !CASES.lines().any(|registered| registered == id) {
        return Err(format!("unknown release case {id}"));
    }
    let rolling = class == "NextSourceCycle";
    match name {
        "test_forwards_observed_metadata_and_downloaded_bytes" => provenance(),
        "test_propagates_owner_rejection" => expect_error(
            binary_origins(1, true),
            "different release workflow or producing attempt",
        ),
        "test_same_commit_reuses_the_published_preview_and_another_commit_does_not" => {
            repeated_landing()
        }
        "test_main_update_uses_its_response_and_rejects_a_different_ref_before_publication" => {
            main_writes()
        }
        "test_real_draft_api_shape_uses_the_release_id" => {
            checked_main(SHA, SHA, "heads/main", true)
        }
        "test_recovery_and_native_event_preserve_selected_commit_and_real_attempt" => {
            landings::both_events()
        }
        "test_config_and_preview_are_selected_at_the_tested_commit" => {
            landings::tested_configuration()
        }
        "test_ordinary_codeql_completion_skips_and_attempt_mismatch_fails" => {
            landings::ordinary_and_mismatch()
        }
        "test_attempt_configuration_and_ineligible_pull_cannot_publish" => landings::invalid_pull(),
        "test_source_and_promotion_revalidate_the_same_pull_and_workflow_attempts" => {
            landings::promote_pull()
        }
        "test_stable_promotion_revalidates_the_published_attempt_and_both_parents" => {
            landings::promote_codeql()
        }
        "test_retry_compares_each_submitted_binary_with_the_published_bytes" => binaries::replay(),
        "test_resumes_only_missing_assets_and_verifies_before_writing" => binaries::resume(),
        "test_draft_notes_are_checked_on_both_complete_responses_before_publication" => {
            binaries::notes()
        }
        "test_dispatch_requires_landed_consumer" => missing_adoption(),
        "test_skipped_or_wrong_platform_does_not_prove_adoption" => both_platform_jobs(),
        "test_validates_both_downloads" => binary_downloads(),
        "test_promotes_the_accepted_source" => accepted_source(rolling),
        "test_rejects_dispatch_with_a_different_source_release_config" => expect_error(
            promote(Adoption::ChangedConfig, rolling),
            "different release config",
        ),
        "test_rejects_different_source_tag_or_skipped_adoption" => incorrect_adoption(rolling),
        "test_forwards_source_release_and_propagates_the_verifier_exit" => expect_error(
            promote(Adoption::Draft, rolling),
            "unexpected release tag, draft or prerelease status",
        ),
        "test_successful_other_candidate_cannot_release_main" => {
            expect_error(promote(Adoption::OtherMain, false), "main differs")
        }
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
