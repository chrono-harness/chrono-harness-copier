use super::{
    Call, consumer_config, exercise_job, expect_error, fixed_config, observe_repo, raw_get,
    read_pages, reference,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono_host_release::verified_recipe::template_publish::host::notes_json;
use serde_json::{Value, json};

const REPO: &str = "chrono-harness/chrono-harness-copier";
const WRAPPER: &str = "bacdf785fd25dfa9f619a85dbd77159e29e5003c";
const MERGED: &str = "9798705dd5eb436307b5c84b56e9b086fdfedc3d";
const BASE: &str = "16ad34c8a6a733f10878dad8bb3d6591edaccf8c";
const HEAD: &str = "792d8e34eafcbfa0a2d404a5386ae876b51a0f16";
const DOWN: &str = "example/host";
const BRANCH: &str = "dependabot/github_actions/dev/actions";
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Codeql,
    Pull,
}
#[derive(Clone, Copy, PartialEq)]
enum Variation {
    Original,
    Ordinary,
    WrongAttempt,
    Disabled,
    BadLocator,
    ManualPull,
    Ineligible,
}

fn config(kind: Kind) -> Value {
    let mut cfg = consumer_config(DOWN, "copier.yml");
    cfg["version"] = json!("0.1.48");
    cfg["check"] = json!({"file":"copier.yml","dependency_landings":true,"pr_check_landings":kind==Kind::Pull});
    cfg
}

struct Landing {
    kind: Kind,
    wrapper: Value,
    originals: Value,
    variation: Variation,
}

impl Landing {
    fn new(kind: Kind, event: &str, variation: Variation) -> Self {
        let originals: Value =
            serde_json::from_str(include_str!("../../../fixtures/landed-dependency.json")).unwrap();
        let wrapper = json!({"id":45916682140_u64,"run_attempt":1,"run_number":15,"event":if variation==Variation::ManualPull{"workflow_dispatch"}else{event},
            "path":if kind==Kind::Pull{".github/workflows/dependency-landing.yml"}else{".github/workflows/copier.yml"},
            "head_sha":WRAPPER,"head_branch":"dev","status":"completed","conclusion":"success","repository":{"full_name":REPO},"head_repository":{"full_name":REPO},
            "display_title":match (kind,variation){(Kind::Pull,Variation::BadLocator)=>"PR check 222/0",(Kind::Pull,_)=>"PR check 222/3",_=>"CodeQL 45895050659/1"}});
        Self {
            kind,
            wrapper,
            originals,
            variation,
        }
    }
    fn run(&self) -> Value {
        if self.kind == Kind::Codeql {
            return self.originals["run"].clone();
        }
        json!({"id":222,"run_attempt":3,"run_number":37,"event":"pull_request","path":".github/workflows/copier.yml",
            "head_sha":HEAD,"head_branch":BRANCH,"conclusion":"success","status":"completed","actor":{"login":"dependabot[bot]"},
            "head_repository":{"full_name":REPO},"repository":{"full_name":REPO},"pull_requests":[]})
    }
    fn expected(&self) -> Value {
        let mut receipt = json!({"id":self.wrapper["id"],"attempt":1,"event":self.wrapper["event"],"pr":108,"sha":MERGED,"base":BASE,"head":HEAD});
        if self.kind == Kind::Pull {
            receipt["pr_check_run"] = json!(222);
            receipt["pr_check_attempt"] = json!(3);
        } else {
            receipt["codeql_run"] = json!(45895050659_u64);
            receipt["codeql_attempt"] = json!(1);
        }
        receipt
    }
    fn series(&self) -> &str {
        if self.kind == Kind::Pull {
            "v0.1.48-alpha.37"
        } else {
            "v0.1.48-alpha.15"
        }
    }
    fn reads(&self) -> Vec<Call> {
        let mut calls = vec![raw_get(
            REPO,
            &format!("compare/{WRAPPER}...dev"),
            json!({"status":"ahead"}),
        )];
        let mut run = self.run();
        if self.kind == Kind::Pull {
            let mut cfg = config(Kind::Pull);
            if self.variation == Variation::Disabled {
                cfg["check"]["pr_check_landings"] = json!(false);
            }
            calls.push(fixed_config(REPO, WRAPPER, &cfg));
            if matches!(
                self.variation,
                Variation::BadLocator | Variation::Disabled | Variation::ManualPull
            ) {
                return calls;
            }
        }
        let path = format!("actions/runs/{}/attempts/{}", run["id"], run["run_attempt"]);
        if self.variation == Variation::WrongAttempt {
            run["run_attempt"] = json!(4);
        }
        calls.push(raw_get(REPO, &path, run));
        if self.variation == Variation::WrongAttempt {
            return calls;
        }
        let mut pull = self.originals["pull"].clone();
        if self.kind == Kind::Pull {
            pull["head"]["ref"] = json!(BRANCH);
            calls.push(raw_get(
                REPO,
                &format!("commits/{HEAD}/pulls?per_page=100&page=1"),
                json!([pull]),
            ));
            if self.variation == Variation::Ineligible {
                pull["merged"] = json!(false);
                pull["state"] = json!("closed");
            }
        } else {
            let associated = if self.variation == Variation::Ordinary {
                json!([])
            } else {
                self.originals["associated"].clone()
            };
            calls.push(raw_get(
                REPO,
                &format!("commits/{MERGED}/pulls?per_page=100&page=1"),
                associated,
            ));
            if self.variation == Variation::Ordinary {
                return calls;
            }
        }
        calls.push(raw_get(REPO, "pulls/108", pull));
        if self.variation == Variation::Ineligible {
            return calls;
        }
        calls.push(raw_get(
            REPO,
            &format!("git/commits/{MERGED}"),
            self.originals["commit"].clone(),
        ));
        let job = |name: &str, step: &str| {
            json!({"name":name,"head_sha":WRAPPER,"run_id":self.wrapper["id"],"run_attempt":1,
            "status":"completed","conclusion":"success","steps":[{"name":step,"conclusion":"success"}]})
        };
        calls.push(read_pages(REPO,"actions/runs/45916682140/attempts/1/jobs?per_page=100",json!([{"jobs":[
            job("Select landed dependency","Select the landed commit"),job(&format!("Check landed {MERGED}"),"Check the landed commit")]}])));
        if self.kind == Kind::Pull {
            calls.push(raw_get(
                REPO,
                &format!("commits/{MERGED}"),
                self.originals["commit"].clone(),
            ));
        }
        calls
    }
    fn preview(&self) -> Result<Value, String> {
        let mut initial = config(self.kind);
        initial["version"] = json!("9.9.9");
        let mut calls = vec![fixed_config(REPO, WRAPPER, &initial)];
        calls.extend(self.reads());
        if self.variation == Variation::Original {
            calls.extend([
                fixed_config(REPO, MERGED, &config(self.kind)),
                raw_get(
                    REPO,
                    &format!("compare/{MERGED}...dev"),
                    json!({"status":"ahead"}),
                ),
                raw_get(REPO, "git/matching-refs/tags/v0.1.48", json!([])),
            ]);
        }
        observe_repo(
            REPO,
            calls,
            json!({"repository":{"full_name":REPO},"workflow_run":self.wrapper}),
            "workflow_run",
            WRAPPER,
        )
    }
    fn verify_preview(&self) -> Result<(), String> {
        let plan = self.preview()?;
        let expected = self.expected();
        let receipt: Value =
            serde_json::from_str(plan["landing"].as_str().ok_or("missing landing output")?)
                .map_err(|e| e.to_string())?;
        if plan["mode"] != "preview"
            || plan["sha"] != MERGED
            || plan["tag"] != self.series()
            || receipt != expected
        {
            return Err(format!("expected {expected}; observed {plan}"));
        }
        Ok(())
    }
    fn stable(&self, stored: &Value, wrong_attempt: bool) -> Result<Value, String> {
        let tag = self.series();
        let accepted = super::adopted_run();
        let downstream = accepted["repository"]["full_name"].as_str().unwrap();
        let adopted = accepted["head_sha"].as_str().unwrap();
        let mut settings = config(self.kind);
        settings["consumer"] =
            super::consumer_config(downstream, "template-adoption.yml")["consumer"].clone();
        let mut calls = vec![
            fixed_config(REPO, WRAPPER, &settings),
            raw_get(downstream, "git/ref/heads/dev", reference(adopted)),
            raw_get(
                downstream,
                &format!(
                    "actions/workflows/template-adoption.yml/runs?event=push&branch=dev&head_sha={adopted}&status=success&per_page=1"
                ),
                json!({"workflow_runs":[accepted]}),
            ),
            super::jobs(
                &accepted,
                json!([{"jobs":[exercise_job("copier",adopted,"render","success")]}]),
            ),
            raw_get(
                downstream,
                &format!("contents/.chrono-harness/template-answers.yml?ref={adopted}"),
                json!({"content":STANDARD.encode(format!("_src_path: gh:{REPO}\n_commit: {tag}"))}),
            ),
            raw_get(REPO, &format!("git/ref/tags/{tag}"), reference(MERGED)),
            fixed_config(REPO, MERGED, &settings),
            raw_get(
                REPO,
                &format!("releases/tags/{tag}"),
                json!({"tag_name":tag,"prerelease":true,"draft":false,"assets":[],
                "body":format!("Preview of {MERGED}\n\nDependency landing\n{}",notes_json(stored,false)?)}),
            ),
        ];
        let mut reread = self.wrapper.clone();
        if wrong_attempt {
            reread["run_attempt"] = json!(2);
        }
        calls.push(raw_get(REPO, "actions/runs/45916682140/attempts/1", reread));
        if !wrong_attempt {
            calls.extend(self.reads());
            if stored == &self.expected() {
                calls.extend([
                    raw_get(
                        REPO,
                        &format!("compare/{MERGED}...dev"),
                        json!({"status":"ahead"}),
                    ),
                    raw_get(
                        REPO,
                        &format!("compare/main...{MERGED}"),
                        json!({"status":"ahead"}),
                    ),
                ]);
            }
        }
        observe_repo(
            REPO,
            calls,
            json!({"repository":{"full_name":REPO},"ref":"refs/heads/dev"}),
            "workflow_dispatch",
            WRAPPER,
        )
    }
}

pub(super) fn both_events() -> Result<(), String> {
    for event in ["workflow_dispatch", "workflow_run"] {
        Landing::new(Kind::Codeql, event, Variation::Original).verify_preview()?;
    }
    Ok(())
}
pub(super) fn tested_configuration() -> Result<(), String> {
    Landing::new(Kind::Codeql, "workflow_dispatch", Variation::Original).verify_preview()
}
pub(super) fn ordinary_and_mismatch() -> Result<(), String> {
    let plan = Landing::new(Kind::Codeql, "workflow_run", Variation::Ordinary).preview()?;
    if plan != json!({"mode":"complete"}) {
        return Err(format!("ordinary completion returned {plan}"));
    }
    expect_error(
        Landing::new(Kind::Codeql, "workflow_run", Variation::WrongAttempt).preview(),
        "different run or attempt",
    )
}
pub(super) fn invalid_pull() -> Result<(), String> {
    for (variation, msg) in [
        (Variation::ManualPull, "not enabled"),
        (Variation::BadLocator, "locator"),
        (Variation::WrongAttempt, "different run or attempt"),
        (Variation::Disabled, "not enabled"),
    ] {
        expect_error(
            Landing::new(Kind::Pull, "workflow_run", variation).preview(),
            msg,
        )?;
    }
    let plan = Landing::new(Kind::Pull, "workflow_run", Variation::Ineligible).preview()?;
    if plan != json!({"mode":"complete"}) {
        return Err(format!("ineligible PR returned {plan}"));
    }
    Ok(())
}
fn promotion(kind: Kind) -> Result<(), String> {
    let landing = Landing::new(kind, "workflow_run", Variation::Original);
    landing.verify_preview()?;
    let original = landing.expected();
    let stable = landing.stable(&original, false)?;
    if stable["mode"] != "stable"
        || stable["sha"] != MERGED
        || stable["preview"] != landing.series()
    {
        return Err(format!("unexpected promotion {stable}"));
    }
    let changes = if kind == Kind::Codeql {
        vec![
            ("base", json!(super::SHA)),
            ("head", json!(super::PREVIOUS)),
            ("event", json!("workflow_dispatch")),
            ("codeql_attempt", json!(2)),
            ("pr", json!(109)),
        ]
    } else {
        vec![("pr_check_attempt", json!(4))]
    };
    for (field, mutation) in changes {
        let mut changed = original.clone();
        changed[field] = mutation;
        expect_error(landing.stable(&changed, false), "preview notes disagree")?;
    }
    expect_error(landing.stable(&original, true), "different run or attempt")
}
pub(super) fn promote_codeql() -> Result<(), String> {
    promotion(Kind::Codeql)
}
pub(super) fn promote_pull() -> Result<(), String> {
    promotion(Kind::Pull)
}
