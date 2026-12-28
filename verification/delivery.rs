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

fn pull_label(empty: bool, single: bool) -> (label: &'static str)
    ensures label == if empty { "'missing'" } else if single { "'unique'" } else { "'ambiguous'" },
{
    match pull_count(empty, single) {
        PullCount::Missing => "'missing'",
        PullCount::Unique => "'unique'",
        PullCount::Ambiguous => "'ambiguous'",
    }
}

// The first argument occupies the low bit in the delivery table.
fn row_facts(index: usize, width: usize) -> (facts: Vec<bool>)
    requires width < usize::BITS,
    ensures facts.len() == width,
        forall|k: usize| k < width ==> #[trigger] facts[k as int] == (index & (1usize << k) != 0),
{
    let mut facts = Vec::new();
    while facts.len() < width
        invariant
            width < usize::BITS, facts.len() <= width,
            forall|k: usize| k < facts.len() ==> #[trigger] facts[k as int] == (index & (1usize << k) != 0),
        decreases width - facts.len(),
    {
        let bit = facts.len();
        facts.push(crate::observation(index, width, bit, false));
    }
    facts
}

spec fn branch_text(args: Seq<&str>, rows: Seq<&str>, indent: Seq<char>) -> Seq<char>
    decreases args.len(),
{
    if args.len() == 0 || forall|i: int| 0 <= i < rows.len() ==> #[trigger] rows[i]@ == rows[0]@ {
        indent + "return "@ + rows[0]@ + "\n"@
    } else {
        indent + "if not "@ + args[0]@ + "():\n"@
        + branch_text(args.drop_first(), Seq::new(rows.len()/2, |i: int| rows[2*i]), indent + "    "@)
        + branch_text(args.drop_first(), Seq::new(rows.len()/2, |i: int| rows[2*i+1]), indent)
    }
}

// A constant subtree must not evaluate any remaining callbacks.
fn emit_branch(args: &[&str], outcomes: &[&str], indent: &str, text: &mut String)
    requires args.len() < usize::BITS, outcomes.len() == 1usize << args.len(),
    ensures final(text)@ == old(text)@ + branch_text(args@, outcomes@, indent@),
    decreases args.len(),
{
    let width = args.len();
    assert(1usize << width > 0) by(bit_vector)
        requires width < usize::BITS;
    reveal(branch_text);
    text.push_str(indent);
    if constant_branch(outcomes) {
        text.push_str("return ");
        text.push_str(outcomes[0]);
        text.push_str("\n");
        return;
    }
    assert(width > 0) by {
        if width == 0 {
            assert(1usize << width == 1usize) by(bit_vector) requires width == 0;
            assert(outcomes.len() == 1);
            assert forall|i: int| 0 <= i < outcomes.len() implies #[trigger] outcomes@[i]@ == outcomes@[0]@ by {}
        }
    }
    assert((1usize << width) as int == 2 * (1usize << (width - 1) as usize) as int)
        by(bit_vector) requires 0 < width < usize::BITS;
    let when_false = branch_rows(outcomes, false);
    let when_true = branch_rows(outcomes, true);
    assert(when_false@ =~= Seq::new(outcomes@.len()/2, |i: int| outcomes@[2*i]));
    assert(when_true@ =~= Seq::new(outcomes@.len()/2, |i: int| outcomes@[2*i+1]));
    text.push_str("if not ");
    text.push_str(args[0]);
    text.push_str("():\n");
    let rest = &args[1..];
    let mut deeper = indent.to_string();
    deeper.push_str("    ");
    emit_branch(rest, &when_false, &deeper, text);
    emit_branch(rest, &when_true, indent, text);
}

fn emit_rule<F: Fn(Vec<bool>) -> &'static str>(args: &[&str], decide: F) -> (text: String)
    requires args.len() < usize::BITS,
        forall|f: Vec<bool>| f.len() == args.len() ==> decide.requires((f,)),
    ensures exists|rows: Seq<&'static str>, inputs: Seq<Vec<bool>>|
        #[trigger] branch_text(args@, rows, "    "@) == text@
        && #[trigger] inputs.len() == rows.len() && rows.len() == 1usize << args.len()
        && forall|i: int| 0 <= i < rows.len() ==>
            decide.ensures((inputs[i],), rows[i]) && inputs[i].len() == args.len()
            && forall|k: usize| k < args.len() ==> #[trigger] inputs[i][k as int] == (i as usize & (1usize << k) != 0),
{
    let mut rows = Vec::new();
    let ghost mut inputs = Seq::<Vec<bool>>::empty();
    while rows.len() < 1usize << args.len()
        invariant
            args.len() < usize::BITS, rows.len() <= 1usize << args.len(),
            forall|f: Vec<bool>| f.len() == args.len() ==> decide.requires((f,)),
            inputs.len() == rows.len(),
            forall|i: int| 0 <= i < rows.len() ==>
                decide.ensures((inputs[i],), rows[i]) && inputs[i].len() == args.len()
                && forall|k: usize| k < args.len() ==> #[trigger] inputs[i][k as int] == (i as usize & (1usize << k) != 0),
        decreases (1usize << args.len()) - rows.len(),
    {
        let facts = row_facts(rows.len(), args.len());
        let label = decide(facts);
        assert(decide.ensures((facts,), label));
        proof { inputs = inputs.push(facts); }
        rows.push(label);
    }
    let mut text = String::new();
    emit_branch(args, &rows, "    ", &mut text);
    assert(text@ == branch_text(args@, rows@, "    "@) && inputs.len() == rows.len());
    text
}
}

pub(crate) use self::tests::expect;

// verus-boundary a8a3832297faa6cf621cda76ad9a90cd30c62449685687fa345debbf6bea28b1 Bind the 13 named predicate adapters, embedded pin files and stdout to the verified rule bodies.
#[verifier::external]
pub fn emit() {
    macro_rules! project_rule {
        ($rule:ident($($arg:ident),+)) => {
            project_rule!(@print $rule($($arg),+), |facts| {
                let [$($arg),+] = facts.as_slice() else { unreachable!() };
                if $rule($(*$arg),+) { "True" } else { "False" }
            });
        };
        (@print $rule:ident($($arg:ident),+), $decide:expr) => {{
            let args = &[$(stringify!($arg)),+];
            let text = emit_rule(args, $decide);
            print!("\n\ndef {}({}):\n{text}", stringify!($rule), args.join(", "));
        }};
    }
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
    project_rule!(@print pull_count(empty, single), |facts| pull_label(facts[0], facts[1]));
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
