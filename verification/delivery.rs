use vstd::prelude::*;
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

fn retained_report(schema: bool, original: bool, no_inline: bool, slot: bool) -> (accepted: bool)
    ensures accepted == (schema && original && no_inline && slot),
{
    schema && original && no_inline && slot
}

fn original_stream(complete: bool, digest_matches: bool) -> (accepted: bool)
    ensures accepted == (complete && digest_matches),
{
    complete && digest_matches
}

fn report_passed(base: bool, candidate: bool, request: bool, judge: bool, publication: bool, no_failure: bool, joined: bool, passed: bool) -> (accepted: bool)
    ensures accepted == (base && candidate && request && judge && publication && no_failure && joined && passed),
{
    base && candidate && request && judge && publication && no_failure && joined && passed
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

pub(crate) fn expect(condition: bool)
    requires condition,
{
    if !condition {
        panic!();
    }
}

fn boundary_expectations() {
    expect(codeql_source(true, true, true, true, true, true, true));
    expect(!codeql_source(true, true, true, true, true, true, false));
    expect(!codeql_source(false, true, true, true, true, true, true));
    expect(codeql_attempt(true, true));
    expect(!codeql_attempt(true, false));
    expect(merge_candidate(true, true, true, true, true));
    expect(!merge_candidate(true, true, true, true, false));
    let outcome = pull_count(true, false);
    assert(outcome is Missing);
    let outcome = pull_count(false, true);
    assert(outcome is Unique);
    let outcome = pull_count(false, false);
    assert(outcome is Ambiguous);
    expect(landed_pull(true, true, true, true, true, true, true));
    expect(!landed_pull(true, true, false, true, true, true, true));
    expect(actions_merge(true, true));
    expect(!actions_merge(false, true));
    expect(!actions_merge(true, false));
    expect(merge_parents(true, true, true, true, true));
    expect(!merge_parents(true, false, true, true, true));
    expect(!merge_parents(true, true, true, true, false));
    expect(artifact_path(true, true, true, true, true));
    expect(!artifact_path(true, true, true, true, false));
    expect(!artifact_path(true, true, false, true, true));
    expect(retained_report(true, true, true, true));
    expect(!retained_report(true, true, false, true));
    expect(original_stream(true, true));
    expect(!original_stream(true, false));
    expect(!original_stream(false, true));
    expect(report_passed(true, true, true, true, true, true, true, true));
    expect(!report_passed(true, true, true, true, true, true, false, true));
    expect(!report_passed(true, true, false, true, true, true, true, true));
    expect(preview_reference(true, true, true, true));
    expect(!preview_reference(true, true, true, false));
    expect(!preview_reference(false, true, true, true));
    expect(published_preview(true, true));
    expect(!published_preview(true, false));
    expect(!published_preview(false, true));
    expect(recorded_landing(true, true, true));
    expect(!recorded_landing(true, true, false));
    expect(!recorded_landing(true, false, true));
    expect(landing_workflow(true, true, true, true, true, true));
    expect(!landing_workflow(true, false, true, true, true, true));
    expect(landing_enabled(true, true));
    expect(!landing_enabled(false, true));
    expect(landing_publication(true, true));
    expect(!landing_publication(false, true));
}

} // verus!

// Evaluate the compiled predicates over all observations, then serialize their
// results. The generated callbacks preserve the adapter's lookup order.
#[verifier::external]
fn emit_rule(name: &str, args: &[&str], decide: impl Fn(&[bool]) -> &'static str) {
    let outcomes = (0..(1usize << args.len()))
        .map(|index| {
            let facts: Vec<bool> = (0..args.len()).map(|bit| index & (1 << bit) != 0).collect();
            decide(&facts)
        })
        .collect::<Vec<_>>();
    println!("\n\ndef {name}({}):", args.join(", "));
    emit_branch(args, &outcomes, "    ");
}

#[verifier::external]
fn emit_branch(args: &[&str], outcomes: &[&str], indent: &str) {
    if outcomes.iter().all(|value| *value == outcomes[0]) {
        println!("{indent}return {}", outcomes[0]);
        return;
    }
    let (when_false, when_true): (Vec<_>, Vec<_>) =
        outcomes.chunks_exact(2).map(|pair| (pair[0], pair[1])).unzip();
    println!("{indent}if not {}():", args[0]);
    emit_branch(&args[1..], &when_false, &format!("{indent}    "));
    emit_branch(&args[1..], &when_true, indent);
}

macro_rules! project_rule {
    ($rule:ident($($arg:ident),+)) => {
        emit_rule(stringify!($rule), &[$(stringify!($arg)),+], |facts| {
            let [$($arg),+] = facts else { unreachable!() };
            if $rule($(*$arg),+) { "True" } else { "False" }
        });
    };
}

#[verifier::external]
pub fn emit() {
    boundary_expectations();
    let plan = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/plan.py");
    let checks = include_str!("../tests/test_release.py");
    assert!(plan.contains("if decide.codeql_source("));
    assert!(checks.contains("plan.successful_run(downstream, \"dev\", workflow, revision)"));
    // The publisher and recipe installer are delivered alongside this plan.
    let publish = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/publish.py");
    let pin = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/publish_pin.py");
    let setup = include_str!("../scaffold/.github/{%if(release_plan)%}release{%endif%}/setup-component.yml");
    assert!(publish.contains("from plan import "));
    assert!(pin.contains("Path(__file__).with_name(\"setup-component.yml\")"));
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
    project_rule!(artifact_path(in_state, canonical, no_parent, literal, unlinked));
    project_rule!(retained_report(schema, original, no_inline, slot));
    project_rule!(original_stream(complete, digest_matches));
    project_rule!(report_passed(base, candidate, request, judge, publication, no_failure, joined, passed));
    project_rule!(preview_reference(different_tag, same_series, commit, source));
    project_rule!(published_preview(exists, public));
    project_rule!(recorded_landing(receipt, source, exact_notes));
    project_rule!(landing_workflow(product, enabled, workflow, repository, completed, successful));
    project_rule!(landing_enabled(copier, enabled));
    project_rule!(landing_publication(preview, has_receipt));
}
