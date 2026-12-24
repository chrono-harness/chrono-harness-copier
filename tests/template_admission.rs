use super::*;

verus! {
pub(super) fn boundary_expectations() {
    let limit = native_limit() as i128;
    let below = -1i128;
    let zero = 0i128;
    let above = 18446744073709551616i128;
    expect(native_seconds(zero >= 0, zero <= limit));
    expect(native_seconds(limit >= 0, limit <= limit));
    expect(!native_seconds(below >= 0, below <= limit));
    expect(!native_seconds(above >= 0, above <= limit));

    expect(array(true, false, false));
    expect(!array(true, true, false));
    expect(!array(true, false, true));
    expect(!array(false, false, false));
    expect(operation_host(true, true, true));
    expect(!operation_host(false, true, true));
    expect(!operation_host(true, false, true));
    expect(!operation_host(true, true, false));
    expect(operation_id(true, true, false));
    expect(!operation_id(false, true, false));
    expect(!operation_id(true, false, false));
    expect(!operation_id(true, true, true));
    expect(matches!(report_slots(false, false, false), ReportSlots::NotArray));
    expect(matches!(report_slots(true, false, false), ReportSlots::NotStrings));
    expect(matches!(report_slots(true, true, false), ReportSlots::Duplicates));
    expect(matches!(report_slots(true, true, true), ReportSlots::InspectPaths));
    expect(report_slot(true, true, false, false, false));
    expect(!report_slot(false, true, false, false, false));
    expect(!report_slot(true, false, false, false, false));
    expect(!report_slot(true, true, true, false, false));
    expect(!report_slot(true, true, false, true, false));
    expect(!report_slot(true, true, false, false, true));

    expect(adapter_keys(true, false, true, false, false));
    expect(adapter_keys(false, true, true, true, true));
    expect(!adapter_keys(false, false, true, true, false));
    expect(!adapter_keys(false, true, false, true, true));
    expect(!adapter_keys(false, false, true, true, true));
    expect(!adapter_crate(true, false));
    expect(!adapter_crate(false, true));
    expect(adapter_crate(true, true));
    expect(adapter_tools(true, true, true, true));
    expect(!adapter_tools(false, true, true, true));
    expect(!adapter_tools(true, false, true, true));
    expect(!adapter_tools(true, true, false, true));
    expect(!adapter_tools(true, true, true, false));
    expect(adapter_name(true, true));
    expect(!adapter_name(false, true));
    expect(!adapter_name(true, false));

    expect(enable_auto_merge(true, true));
    expect(!enable_auto_merge(true, false));
    expect(!enable_auto_merge(false, true));
    expect(auto_merge(true, true, true, false, false));
    expect(!auto_merge(false, true, true, false, false));
    expect(!auto_merge(true, false, true, false, false));
    expect(!auto_merge(true, true, false, false, false));
    expect(!auto_merge(true, true, true, true, false));
    expect(!auto_merge(true, true, true, false, true));
}
}

#[verifier::external]
pub(super) fn check_projection(accepted: [bool; 5]) {
    for row in 0..32 {
        let facts = std::array::from_fn(|i| crate::observation(row, 5, i, false));
        let [base, dependabot, same_repository, fork, draft] = facts;
        assert_eq!(
            auto_merge(base, dependabot, same_repository, fork, draft),
            facts == accepted,
            "auto-merge decision differs from the emitted conjunction"
        );
    }
}
