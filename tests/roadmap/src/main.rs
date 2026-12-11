mod policy;
use policy::Outcome;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

const CASES: &str = include_str!("../../fixtures/roadmap-calls.json");

fn read_message(input: &mut impl BufRead) -> Result<Value, String> {
    let mut line = String::new();
    input.read_line(&mut line).map_err(|e| e.to_string())?;
    serde_json::from_str(&line).map_err(|e| e.to_string())
}

fn send(output: &mut impl Write, message: &Value) -> Result<(), String> {
    serde_json::to_writer(&mut *output, message).map_err(|e| e.to_string())?;
    writeln!(output)
        .and_then(|()| output.flush())
        .map_err(|e| e.to_string())
}

fn expect(observed: &Value, expected: &Value) -> Result<(), String> {
    if observed == expected {
        Ok(())
    } else {
        Err(format!("expected {expected}, observed {observed}"))
    }
}

fn outcome(value: &Value) -> Result<Outcome, String> {
    match value.as_str() {
        Some("resolved") => Ok(Outcome::Resolved),
        Some("client-error") => Ok(Outcome::ClientError),
        Some("driver-error") => Ok(Outcome::DriverError),
        _ => Err(format!("unknown roadmap result {value}")),
    }
}

pub fn run(mode: &str, id: usize, trial: usize) -> Result<u8, String> {
    let cases: Value = serde_json::from_str(CASES).map_err(|e| e.to_string())?;
    let case = cases
        .get(id)
        .and_then(|c| c["trials"].get(trial))
        .ok_or("unknown roadmap trial")?;
    let calls = case["calls"]
        .as_array()
        .ok_or("missing recorded requests")?;
    let mut input = io::stdin().lock();
    match mode {
        "roadmap-test-peer" => {
            expect(&read_message(&mut input)?, &case["request"])?;
            let mut output = io::stdout().lock();
            for call in calls {
                let mut request = call["request"].clone();
                if let Some(fields) = call["references"].as_object() {
                    request
                        .as_object_mut()
                        .ok_or("invalid mock request")?
                        .extend(fields.clone());
                }
                send(&mut output, &request)?;
                expect(&read_message(&mut input)?, &call["reply"])?;
            }
            match case["result"].as_str() {
                Some("resolved") => {
                    send(&mut output, &json!({"done":true}))?;
                    Ok(0)
                }
                Some("client-error") => {
                    send(&mut output, &json!({"rejected":true}))?;
                    Ok(2)
                }
                Some("driver-error") => {
                    send(
                        &mut output,
                        &json!({"failed_command": case["failed_command"], "error": case["error"]}),
                    )?;
                    Ok(2)
                }
                _ => Err("unknown roadmap result".into()),
            }
        }
        "roadmap-test-observe" => {
            let observed = read_message(&mut input)?;
            expect(
                &observed["command"],
                &json!(["chrono-host-release", "roadmap-client-v1"]),
            )?;
            let expected: Vec<_> = calls.iter().map(|call| &call["request"]).collect();
            expect(&observed["calls"], &json!(expected))?;
            if let Some(milestones) = calls
                .iter()
                .find(|call| call["request"]["method"] == "listMilestones")
                .and_then(|call| call["reply"]["data"].as_array())
            {
                let created = calls
                    .iter()
                    .filter(|call| {
                        call["request"]["method"] == "createMilestone"
                            && call["reply"].get("data").is_some()
                    })
                    .count();
                let positions: Vec<_> = (milestones.len()..milestones.len() + created).collect();
                expect(&observed["length"], &json!(milestones.len() + created))?;
                expect(&observed["positions"], &json!(positions))?;
            }
            if case["result"] == "driver-error" {
                let command = case["failed_command"]
                    .as_str()
                    .ok_or("missing original command")?;
                let expected = json!({"message": format!("Command failed: chrono-host-release {command}"),
                    "status": 2, "signal": null, "output": [null, "", null], "stdout": "", "stderr": null, "child_pid_matches": true});
                expect(&observed["error"], &expected)?;
            }
            if !policy::accepted(
                outcome(&case["result"])?,
                outcome(&observed["result"])?,
                observed["peer_exit"].as_i64(),
            ) {
                return Err(format!("unexpected result or fixture exit: {observed}"));
            }
            Ok(0)
        }
        _ => Err("unknown roadmap test operation".into()),
    }
}

fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [mode, id, trial] => id
            .parse()
            .ok()
            .zip(trial.parse().ok())
            .ok_or_else(|| "invalid roadmap trial number".to_owned())
            .and_then(|(id, trial)| run(mode, id, trial)),
        _ => Err("expected roadmap operation, case and trial".into()),
    };
    match result {
        Ok(status) => std::process::ExitCode::from(status),
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::from(1)
        }
    }
}
