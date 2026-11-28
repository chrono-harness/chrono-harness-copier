use crate::delivery::{artifact_path, expect};
use crate::render_selection::table;
use vstd::prelude::*;

verus! {

fn native_limit() -> (limit: u64)
    ensures limit as int == 18446744073709551615,
{
    u64::MAX
}

fn native_seconds(at_least_zero: bool, at_most_limit: bool) -> (accepted: bool)
    ensures accepted == (at_least_zero && at_most_limit),
{
    at_least_zero && at_most_limit
}

fn array(sequence: bool, string: bool, mapping: bool) -> (accepted: bool)
    ensures accepted == (sequence && !string && !mapping),
{
    sequence && !string && !mapping
}

enum ReportSlots {
    NotArray,
    NotStrings,
    Duplicates,
    InspectPaths,
}

fn report_slots(array: bool, strings: bool, unique: bool) -> (next: ReportSlots)
    ensures
        (next is NotArray) == !array,
        (next is NotStrings) == (array && !strings),
        (next is Duplicates) == (array && strings && !unique),
        (next is InspectPaths) == (array && strings && unique),
{
    if !array {
        ReportSlots::NotArray
    } else if !strings {
        ReportSlots::NotStrings
    } else if !unique {
        ReportSlots::Duplicates
    } else {
        ReportSlots::InspectPaths
    }
}

fn report_slot(in_state: bool, literal: bool, empty: bool, dot: bool, parent: bool) -> (accepted: bool)
    ensures accepted == (in_state && literal && !empty && !dot && !parent),
{
    artifact_path(in_state, !empty && !dot, !parent, literal, true)
}

fn adapter_keys(one: bool, three: bool, crate_key: bool, binary_key: bool, tools_key: bool) -> (accepted: bool)
    ensures accepted == (crate_key && ((one && !binary_key && !tools_key) || (three && binary_key && tools_key))),
{
    if !crate_key {
        false
    } else if binary_key || tools_key {
        three && binary_key && tools_key
    } else {
        one
    }
}

fn adapter_crate(keys: bool, crate_name: bool) -> (accepted: bool)
    ensures accepted == (keys && crate_name),
{
    keys && crate_name
}

fn adapter_tools(binary: bool, array: bool, nonempty: bool, unique: bool) -> (accepted: bool)
    ensures accepted == (binary && array && nonempty && unique),
{
    binary && array && nonempty && unique
}

fn adapter_name(string: bool, matches_name: bool) -> (accepted: bool)
    ensures accepted == (string && matches_name),
{
    string && matches_name
}

fn enable_auto_merge(updates: bool, selected: bool) -> (enabled: bool)
    ensures enabled == (updates && selected),
{
    updates && selected
}

fn auto_merge(base: bool, dependabot: bool, same_repository: bool, fork: bool, draft: bool) -> (accepted: bool)
    ensures accepted == (base && dependabot && same_repository && !fork && !draft),
{
    base && dependabot && same_repository && !fork && !draft
}

fn boundary_expectations() {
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

} // verus!

#[verifier::external]
pub fn emit() {
    boundary_expectations();
    println!("{{%- set native_limit = {} -%}}", native_limit());
    table("native_seconds", |[at_least_zero, at_most_limit]| {
        native_seconds(at_least_zero, at_most_limit).to_string()
    });
    table("array", |[sequence, string, mapping]| array(sequence, string, mapping).to_string());
    table("report_slots", |[array, strings, unique]| {
        format!("{:?}", match report_slots(array, strings, unique) {
            ReportSlots::NotArray => "报告路径必须是数组",
            ReportSlots::NotStrings => "每项报告路径都必须是字符串",
            ReportSlots::Duplicates => "报告路径必须唯一",
            ReportSlots::InspectPaths => "",
        })
    });
    table("report_slot", |[state, literal, empty, dot, parent]| {
        report_slot(state, literal, empty, dot, parent).to_string()
    });
    table("adapter_keys", |[one, three, crate_key, binary, tools]| {
        adapter_keys(one, three, crate_key, binary, tools).to_string()
    });
    table("adapter_crate", |[keys, crate_name]| adapter_crate(keys, crate_name).to_string());
    table("adapter_tools", |[binary, array, nonempty, unique]| {
        adapter_tools(binary, array, nonempty, unique).to_string()
    });
    table("adapter_name", |[string, matches_name]| adapter_name(string, matches_name).to_string());
    table("enable_auto_merge", |[updates, selected]| enable_auto_merge(updates, selected).to_string());
    emit_auto_merge();
}

#[verifier::external]
fn emit_auto_merge() {
    let observations = [
        ("github.event.pull_request.base.ref == {{ base }}", true),
        ("github.event.pull_request.user.login == 'dependabot[bot]'", true),
        ("github.event.pull_request.head.repo.full_name == github.repository", true),
        ("github.event.pull_request.head.repo.fork", false),
        ("github.event.pull_request.draft", false),
    ];
    let decide = |[base, dependabot, same_repository, fork, draft]: [bool; 5]| {
        auto_merge(base, dependabot, same_repository, fork, draft)
    };
    let accepted = observations.map(|(_, value)| value);
    assert!(decide(accepted));
    let required = std::array::from_fn::<_, 5, _>(|index| {
        let mut input = accepted;
        input[index] = !input[index];
        !decide(input)
    });
    for bits in 0..(1 << required.len()) {
        let input = std::array::from_fn(|index| bits & (1 << index) != 0);
        let projected = (0..required.len()).all(|index| !required[index] || input[index] == accepted[index]);
        assert_eq!(decide(input), projected, "auto-merge decision differs from the emitted conjunction");
    }
    let terms: Vec<_> = observations.into_iter().zip(required).filter_map(|((term, positive), needed)| {
        needed.then(|| if positive { term.to_string() } else { format!("!{term}") })
    }).collect();
    println!("{{%- macro auto_merge(base) -%}}");
    println!("{}", terms.join(" &&\n"));
    println!("{{%- endmacro -%}}");
}
