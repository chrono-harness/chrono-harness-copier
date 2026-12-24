use crate::delivery::{artifact_path, expect};
use crate::render_selection::table;
use vstd::prelude::*;

#[path = "../tests/template_admission.rs"]
mod tests;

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

fn operation_host(managed: bool, registered: bool, compatible: bool) -> (accepted: bool)
    ensures accepted == (managed && registered && compatible),
{
    managed && registered && compatible
}

fn operation_id(string: bool, literal: bool, reserved: bool) -> (accepted: bool)
    ensures accepted == (string && literal && !reserved),
{
    string && literal && !reserved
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
fn merge_terms() -> (terms: [bool; 5])
    ensures terms@[0] && terms@[1] && terms@[2] && !terms@[3] && !terms@[4],
{
    [true, true, true, false, false]
}
} // verus!

// verus-boundary c556712b1807657eaf7c5905c172cdc134b76a6fbec73c3879982d49d375acf6 Format the admitted template settings as Jinja literals.
#[verifier::external]
pub fn emit() {
    tests::boundary_expectations();
    println!("{{%- set native_limit = {} -%}}", native_limit());
    table("native_seconds", |[at_least_zero, at_most_limit]| {
        native_seconds(at_least_zero, at_most_limit).to_string()
    });
    table("array", |[sequence, string, mapping]| array(sequence, string, mapping).to_string());
    table("operation_host", |[managed, registered, compatible]| {
        operation_host(managed, registered, compatible).to_string()
    });
    table("operation_id", |[string, literal, reserved]| {
        operation_id(string, literal, reserved).to_string()
    });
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

// verus-boundary b7fb53f3f4fae1ef9a4e6d952170ab29bebc8765609b867767def04b7c2f2f0d Print the signed workflow terms from merge_terms after all 32 rows agree.
#[verifier::external]
fn emit_auto_merge() {
    let observations = [
        "github.event.pull_request.base.ref == {{ base }}",
        "github.event.pull_request.user.login == 'dependabot[bot]'",
        "github.event.pull_request.head.repo.full_name == github.repository",
        "github.event.pull_request.head.repo.fork",
        "github.event.pull_request.draft",
    ];
    let accepted = merge_terms();
    tests::check_projection(accepted);
    let terms: Vec<_> = observations.into_iter().zip(accepted).map(|(term, positive)| {
        if positive { term.to_string() } else { format!("!{term}") }
    }).collect();
    println!("{{%- macro auto_merge(base) -%}}");
    println!("{}", terms.join(" &&\n"));
    println!("{{%- endmacro -%}}");
}
