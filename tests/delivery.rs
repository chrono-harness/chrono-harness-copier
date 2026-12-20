use super::*;

verus! {
pub(crate) fn expect(condition: bool)
    requires condition,
{
    if !condition {
        std::panic!();
    }
}

pub(super) fn boundary_expectations() {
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
