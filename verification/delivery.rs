use vstd::prelude::*;

#[path = "../tests/delivery.rs"]
mod tests;
use vstd::vpanic as panic;

verus! {

fn codeql_source(repository: bool, workflow: bool, event: bool, branch: bool, completed: bool, successful: bool, commit: bool) -> (accepted: bool)
    ensures accepted == (repository && workflow && event && branch && completed && successful && commit),
{
    repository && workflow && event && branch && completed && successful && commit
}

fn codeql_attempt(run: bool, attempt: bool) -> (accepted: bool)
    ensures accepted == (run && attempt),
{
    run && attempt
}

fn merge_candidate(commit: bool, merged: bool, branch: bool, repository: bool, dependabot: bool) -> (accepted: bool)
    ensures accepted == (commit && merged && branch && repository && dependabot),
{
    commit && merged && branch && repository && dependabot
}

enum PullCount {
    Missing,
    Unique,
    Ambiguous,
}

fn pull_count(empty: bool, single: bool) -> (outcome: PullCount)
    ensures
        outcome is Missing <==> empty,
        outcome is Unique <==> !empty && single,
        outcome is Ambiguous <==> !empty && !single,
{
    if empty {
        PullCount::Missing
    } else if single {
        PullCount::Unique
    } else {
        PullCount::Ambiguous
    }
}

fn landed_pull(number: bool, merged: bool, time: bool, commit: bool, repository: bool, branch: bool, dependabot: bool) -> (accepted: bool)
    ensures accepted == (number && merged && time && commit && repository && branch && dependabot),
{
    number && merged && time && commit && repository && branch && dependabot
}

fn actions_merge(actor: bool, automatic: bool) -> (accepted: bool)
    ensures accepted == (actor && automatic),
{
    actor && automatic
}

fn merge_parents(commit: bool, pair: bool, valid_oids: bool, repository: bool, second_is_head: bool) -> (accepted: bool)
    ensures accepted == (commit && pair && valid_oids && repository && second_is_head),
{
    commit && pair && valid_oids && repository && second_is_head
}

pub(crate) fn artifact_path(in_state: bool, canonical: bool, no_parent: bool, literal: bool, unlinked: bool) -> (accepted: bool)
    ensures accepted == (in_state && canonical && no_parent && literal && unlinked),
{
    in_state && canonical && no_parent && literal && unlinked
}

fn preview_reference(different_tag: bool, same_series: bool, commit: bool, source: bool) -> (accepted: bool)
    ensures accepted == (different_tag && same_series && commit && source),
{
    different_tag && same_series && commit && source
}

fn published_preview(exists: bool, public: bool) -> (accepted: bool)
    ensures accepted == (exists && public),
{
    exists && public
}

fn recorded_landing(receipt: bool, source: bool, exact_notes: bool) -> (accepted: bool)
    ensures accepted == (receipt && source && exact_notes),
{
    receipt && source && exact_notes
}

fn landing_workflow(product: bool, enabled: bool, workflow: bool, repository: bool, completed: bool, successful: bool) -> (accepted: bool)
    ensures accepted == (product && enabled && workflow && repository && completed && successful),
{
    product && enabled && workflow && repository && completed && successful
}

fn landing_enabled(copier: bool, enabled: bool) -> (accepted: bool)
    ensures accepted == (copier && enabled),
{
    copier && enabled
}

fn landing_publication(preview: bool, has_receipt: bool) -> (accepted: bool)
    ensures accepted == (preview && has_receipt),
{
    preview && has_receipt
}
// Adjacent rows differ in the next callback's value.
fn branch_rows<'a>(rows: &[&'a str], positive: bool) -> (branch: Vec<&'a str>)
    requires rows.len() % 2 == 0,
    ensures branch.len() == rows.len() / 2,
        forall|i: int| 0 <= i < branch.len() ==> #[trigger] branch@[i] == rows@[2*i + if positive { 1int } else { 0int }],
{
    let mut branch = Vec::new();
    while branch.len() < rows.len() / 2
        invariant
            branch.len() <= rows.len() / 2,
            forall|i: int| 0 <= i < branch.len() ==> #[trigger] branch@[i] == rows@[2*i + if positive { 1int } else { 0int }],
        decreases rows.len() / 2 - branch.len(),
    {
        branch.push(rows[2 * branch.len() + if positive { 1 } else { 0 }]);
    }
    branch
}

fn constant_branch(outcomes: &[&str]) -> (constant: bool)
    requires outcomes.len() > 0,
    ensures constant == (forall|i: int| 0 <= i < outcomes.len() ==> #[trigger] outcomes@[i]@ == outcomes@[0]@),
{
    let mut i = 0;
    while i < outcomes.len()
        invariant
            i <= outcomes.len(), outcomes.len() > 0,
            forall|j: int| 0 <= j < i ==> #[trigger] outcomes@[j]@ == outcomes@[0]@,
        decreases outcomes.len() - i,
    {
        if outcomes[i] != outcomes[0] {
            assert(outcomes@[i as int]@ != outcomes@[0]@);
            return false;
        }
        i += 1;
    }
    true
}
} // verus!

// Evaluate the compiled predicates over all observations, then serialize their
// results. The generated callbacks preserve the adapter's lookup order.
// verus-boundary 7463809c44b6dc961fa0f476790aa04d714fe5b607762956cddb0e10cd24120b Serialize callback results using the verified observation order.
#[verifier::external]
fn emit_rule(name: &str, args: &[&str], decide: impl Fn(&[bool]) -> &'static str) {
    let outcomes = (0..(1usize << args.len()))
        .map(|index| {
            let facts: Vec<bool> = (0..args.len()).map(|bit| crate::observation(index, args.len(), bit, false)).collect();
            decide(&facts)
        })
        .collect::<Vec<_>>();
    println!("\n\ndef {name}({}):", args.join(", "));
    emit_branch(args, &outcomes, "    ");
}

// verus-boundary 94bd4ac8e7556a3a68355a09d1a61e8fdc6d7c8a687e8b03a76112c08eea011b Print Python branches using constant_branch and branch_rows.
#[verifier::external]
fn emit_branch(args: &[&str], outcomes: &[&str], indent: &str) {
    if constant_branch(outcomes) {
        println!("{indent}return {}", outcomes[0]);
        return;
    }
    let when_false = branch_rows(outcomes, false);
    let when_true = branch_rows(outcomes, true);
    println!("{indent}if not {}():", args[0]);
    emit_branch(&args[1..], &when_false, &format!("{indent}    "));
    emit_branch(&args[1..], &when_true, indent);
}

pub(crate) use self::tests::expect;

macro_rules! project_rule {
    ($rule:ident($($arg:ident),+)) => {
        emit_rule(stringify!($rule), &[$(stringify!($arg)),+], |facts| {
            let [$($arg),+] = facts else { unreachable!() };
            if $rule($(*$arg),+) { "True" } else { "False" }
        });
    };
}

// verus-boundary c082047fb1f96deeff26187759b66a54edc2466f3777496c1fb75c12f4bba205 Format the named release predicates as a Python module on stdout.
#[verifier::external]
pub fn emit() {
    tests::boundary_expectations();
    let pin = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/publish_pin.py");
    let pin_test = include_str!("../tests/test_publish_pin.py");
    let setup = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/setup-component.yml");
    // The release verifier resolves setup-component.yml next to this launcher.
    assert!(pin.contains("__file__, str(shutil.get_terminal_size().columns)"));
    // The Python mock exercises the same external command and template lookup mode.
    for argument in ["publish-component-action", "--copier-cli"] {
        assert!(pin.contains(argument) && pin_test.contains(argument));
    }
    assert!(setup.contains("COMPONENT_RECIPE: ${{ github.action_path }}/mise.toml"));
    print!("\"\"\"Generated from verification/delivery.rs. Inputs are ordered observations.\"\"\"");
    project_rule!(codeql_source(repository, workflow, event, branch, completed, successful, commit));
    project_rule!(codeql_attempt(run, attempt));
    project_rule!(merge_candidate(commit, merged, branch, repository, dependabot));
    emit_rule("pull_count", &["empty", "single"], |facts| match pull_count(facts[0], facts[1]) {
        PullCount::Missing => "'missing'",
        PullCount::Unique => "'unique'",
        PullCount::Ambiguous => "'ambiguous'",
    });
    project_rule!(landed_pull(number, merged, time, commit, repository, branch, dependabot));
    project_rule!(actions_merge(actor, automatic));
    project_rule!(merge_parents(commit, pair, valid_oids, repository, second_is_head));
    project_rule!(preview_reference(different_tag, same_series, commit, source));
    project_rule!(published_preview(exists, public));
    project_rule!(recorded_landing(receipt, source, exact_notes));
    project_rule!(landing_workflow(product, enabled, workflow, repository, completed, successful));
    project_rule!(landing_enabled(copier, enabled));
    project_rule!(landing_publication(preview, has_receipt));
}
