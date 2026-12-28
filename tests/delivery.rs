use super::*;

verus! {
pub(crate) fn expect(condition: bool)
    requires condition,
{
    if !condition {
        std::panic!();
    }
}

fn output_expectations() {
    let first = row_facts(1, 2);
    let second = row_facts(2, 2);
    assert(1usize << 2usize == 4usize) by(bit_vector);
    assert(1usize & (1usize << 0usize) == 1 && 1usize & (1usize << 1usize) == 0
        && 2usize & (1usize << 0usize) == 0 && 2usize & (1usize << 1usize) == 2) by(bit_vector);
    assert(first[0] && !first[1] && !second[0] && second[1]);
    let empty = pull_label(true, true);
    let one = pull_label(false, true);
    let many = pull_label(false, false);
    assert(empty == "'missing'" && one == "'unique'" && many == "'ambiguous'");

    // Empty terminates immediately. Only the nonempty branch asks about single.
    let args = ["empty", "single"];
    let select = |f: Vec<bool>| -> (label: &'static str)
        requires f.len() == 2
        ensures label == if f[0] { "'missing'" } else if f[1] { "'unique'" } else { "'ambiguous'" }
    { pull_label(f[0], f[1]) };
    let text = emit_rule(&args, select);
    assert(0usize & (1usize << 0usize) == 0 && 0usize & (1usize << 1usize) == 0
        && 3usize & (1usize << 0usize) == 1) by(bit_vector);
    reveal(branch_text);
    let ghost tab = "    "@;
    let ghost inner = tab + tab;
    let ghost large = inner + tab + "return "@ + "'ambiguous'"@ + "\n"@;
    let ghost unique = inner + "return "@ + "'unique'"@ + "\n"@;
    let ghost missing = tab + "return "@ + "'missing'"@ + "\n"@;
    let ghost nonempty = inner + "if not "@ + "single"@ + "():\n"@ + large + unique;
    assert(branch_text(seq![], seq![many], inner + tab) == large);
    assert(branch_text(seq![], seq![one], inner) == unique);
    assert(branch_text(seq!["single"], seq![empty, empty], tab) == missing);
    let ghost values = seq![many, one];
    assert(values[1]@ != values[0]@);
    assert(seq!["single"].drop_first() =~= seq![]);
    assert(Seq::new(1, |i: int| values[2*i]) =~= seq![many]);
    assert(Seq::new(1, |i: int| values[2*i+1]) =~= seq![one]);
    assert(branch_text(seq!["single"], seq![many, one], inner) == nonempty);
    let ghost rows = seq![many, empty, one, empty];
    let ghost (actual, inputs) = choose|r: Seq<&'static str>, fs: Seq<Vec<bool>>|
        #[trigger] branch_text(args@, r, tab) == text@
        && #[trigger] fs.len() == r.len() && r.len() == 4
        && forall|i: int| 0 <= i < r.len() ==>
            select.ensures((fs[i],), r[i]) && fs[i].len() == 2
            && forall|k: usize| k < 2 ==> #[trigger] fs[i][k as int] == (i as usize & (1usize << k) != 0);
    assert(!inputs[0][0] && !inputs[0][1] && inputs[1][0]);
    assert(!inputs[2][0] && inputs[2][1] && inputs[3][0]);
    assert(actual =~= rows);
    assert(rows[1]@ != rows[0]@);
    assert(seq!["empty", "single"].drop_first() =~= seq!["single"]);
    assert(Seq::new(2, |i: int| rows[2*i]) =~= values);
    assert(Seq::new(2, |i: int| rows[2*i+1]) =~= seq![empty, empty]);
    assert(text@ == branch_text(seq!["empty", "single"], rows, tab));
    assert(text@ == tab + "if not "@ + "empty"@ + "():\n"@ + nonempty + missing);
}

pub(super) fn boundary_expectations() {
    output_expectations();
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
}
