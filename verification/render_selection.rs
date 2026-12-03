use crate::install_selection::{channel, selection, Override, Selection};
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy)]
enum Retention { None, Reports, Native, Both }

fn retention(reports: bool, native: bool) -> (out: Retention)
    ensures
        (out is Reports) == (reports && !native),
        (out is Native) == (!reports && native),
        (out is Both) == (reports && native),
        (out is None) == (!reports && !native),
{
    match (reports, native) {
        (false, false) => Retention::None,
        (true, false) => Retention::Reports,
        (false, true) => Retention::Native,
        (true, true) => Retention::Both,
    }
}

fn include_setup(features: bool, check: bool, reports: bool, native: bool) -> (out: bool)
    ensures out == (features || check || reports || native),
{
    features || check || !matches!(retention(reports, native), Retention::None)
}

fn include_tool(from_features: bool, report_runner: bool, native_bootstrap: bool) -> (out: bool)
    ensures out == (from_features || report_runner || native_bootstrap),
{
    from_features || report_runner || native_bootstrap
}

enum CheckKind { Other, Registered, MissingFeatures }

fn select_check(enabled: bool, full: bool, native: bool) -> (out: CheckKind)
    ensures
        (out is Registered) == (enabled && full && native),
        (out is MissingFeatures) == (enabled && !full && native),
{
    if !enabled || !native {
        CheckKind::Other
    } else if full {
        CheckKind::Registered
    } else {
        CheckKind::MissingFeatures
    }
}

fn accepts_repository(pr: bool, supplied: bool, owner_and_name: bool) -> (out: bool)
    ensures out == ((!pr && !supplied) || owner_and_name),
{
    !pr && !supplied || owner_and_name
}

fn accepts_channel(pinned_allowed: bool, pinned: bool, named: bool, exact: bool) -> (out: bool)
    ensures out == ((pinned_allowed && pinned) || named || exact),
{
    matches!(channel(pinned_allowed && pinned || named, true, exact), Override::Use)
}

fn accepts_override(selected: bool, organization: bool, valid: bool) -> (out: bool)
    ensures out == (selected && organization && valid),
{
    selected && organization && valid
}

fn effective_channel(has_override: bool) -> (out: bool)
    ensures out == has_override,
{
    matches!(selection(false, has_override), Selection::Override)
}

fn boundary_expectations() {
    let both = retention(true, true);
    let native = retention(false, true);
    assert(both is Both && native is Native);
    let observed = include_setup(false, false, false, false);
    assert(!observed);
    let observed = include_setup(false, true, false, false);
    assert(observed);
    let observed = include_setup(false, false, true, false);
    assert(observed);
    let observed = include_setup(false, false, false, true);
    assert(observed);
    let observed = include_tool(true, true, false);
    assert(observed);
    let observed = include_tool(false, false, true);
    assert(observed);
    let observed = include_tool(false, false, false);
    assert(!observed);
    let full_native = select_check(true, true, true);
    let partial_native = select_check(true, false, true);
    let partial_custom = select_check(true, false, false);
    let disabled_native = select_check(false, false, true);
    assert(full_native is Registered && partial_native is MissingFeatures);
    assert(!(partial_custom is Registered) && !(partial_custom is MissingFeatures));
    assert(!(disabled_native is Registered) && !(disabled_native is MissingFeatures));
    let observed = accepts_repository(false, false, false);
    assert(observed);
    let observed = accepts_repository(true, false, false);
    assert(!observed);
    let observed = accepts_repository(false, true, false);
    assert(!observed);
    let observed = accepts_repository(true, true, true);
    assert(observed);
    let observed = accepts_channel(true, true, false, false);
    assert(observed);
    let observed = accepts_channel(false, true, false, false);
    assert(!observed);
    let observed = accepts_channel(false, false, true, false);
    assert(observed);
    let observed = accepts_channel(false, false, false, true);
    assert(observed);
    let observed = accepts_channel(true, false, false, false);
    assert(!observed);
    let observed = accepts_override(false, true, true);
    assert(!observed);
    let observed = accepts_override(true, false, true);
    assert(!observed);
    let observed = accepts_override(true, true, false);
    assert(!observed);
    let observed = accepts_override(true, true, true);
    assert(observed);
    let inherited = effective_channel(false);
    let overridden = effective_channel(true);
    assert(!inherited && overridden);
}

} // verus!

#[verifier::external]
pub(crate) fn table<const N: usize>(name: &str, value: impl Fn([bool; N]) -> String) {
    println!("{{%- set {name} = {{");
    for index in 0..(1 << N) {
        let inputs = std::array::from_fn(|bit| index & (1 << (N - bit - 1)) != 0);
        let keys = inputs.map(|flag| if flag { "true" } else { "false" });
        println!("    ({}{}): {},", keys.join(", "), if N == 1 { "," } else { "" }, value(inputs));
    }
    println!("}} -%}}");
}

verus! {
// This selector is deployed in Node. Keep its supported inputs explicit.
fn roadmap_english(code: &[u8]) -> (english: bool)
    ensures english == (code.len() == 2 && code[0] == 101u8 && code[1] == 110u8),
{
    code.len() == 2 && code[0] == 101u8 && code[1] == 110u8
}
}

#[verifier::external]
fn check_roadmap_locale() {
    let script = include_str!("../.github/roadmap.cjs");
    let scaffold = include_str!("../scaffold/.github/{%if(manage_roadmap)%}roadmap.cjs{%endif%}");
    assert_eq!(script, scaffold);
    let workflow = include_str!("../scaffold/.github/workflows/{%if(manage_roadmap)%}issue-roadmap.yml{%endif%}.jinja");
    let checks = include_str!("../tests/check_render.py");
    assert!(workflow.contains("{% if language == 'en' -%}\nenv:\n  CHRONO_ROADMAP_LANGUAGE: en\n{% endif -%}"));
    assert!(checks.contains("CHRONO_ROADMAP_LANGUAGE: en"));
    // Bind Node's exact-match predicate to the accepted language codes.
    let predicate = ["en", "zh-CN"].into_iter()
        .filter(|code| roadmap_english(code.as_bytes()))
        .map(|code| format!("process.env.CHRONO_ROADMAP_LANGUAGE === '{code}'"))
        .collect::<Vec<_>>().join(" || ");
    assert!(script.lines().any(|line| line == format!("const english = {predicate}")));
}

#[verifier::external]
fn check_repository_validator() {
    // The product check compares the entire shipped projection and runs Copier's validator.
    let projection = include_str!("../render-selection.jinja");
    assert!(projection.starts_with("{# Generated by verification/render_selection.rs. #}"));
    let source = include_str!("../copier.yml");
    let (_, question) = source.split_once("\nrepository:\n").expect("missing Copier repository question");
    let (question, _) = question.split_once("\ndev_branch:").expect("missing next Copier question");
    let (_, validator) = question.split_once("  validator: >-\n").expect("missing Copier repository validator");
    assert_eq!(validator, r#"    {%- import 'render-selection.jinja' as policy -%}
    {%- if not policy.repository['pr' in features, not not repository, not not (repository | regex_search(policy.repository_pattern))] -%}
    {{ messages.repo_name }}
    {%- endif -%}"#);
    let checks = include_str!("../tests/check.sh");
    assert!(checks.contains(r#"copier copy --defaults --vcs-ref HEAD -d repository=sample/.github "$PWD" "$stage/default""#));
    assert!(checks.contains(r#"reject_render '请输入 owner/name' -d repository=sample/.github-extra"#));
}

#[verifier::external]
pub fn emit() {
    boundary_expectations();
    check_repository_validator();
    check_roadmap_locale();
    println!("{{# Generated by verification/render_selection.rs. #}}");
    crate::install_selection::emit_digest_columns();
    table("setup", |[features, check, reports, native]| {
        include_setup(features, check, reports, native).to_string()
    });
    table("maintenance", |[reports, native]| {
        format!("{:?}", match retention(reports, native) {
            Retention::None => "",
            Retention::Reports => "reports",
            Retention::Native => "native",
            Retention::Both => "both",
        })
    });
    table("include_tool", |[feature, report, native]| {
        include_tool(feature, report, native).to_string()
    });
    println!("{{%- set native_check_command = 'chrono-harness check' -%}}");
    println!("{{%- macro full_features(features, tool_dependencies) -%}}");
    println!("    {{%- if features | sort == tool_dependencies | list | sort -%}}1{{%- endif -%}}");
    println!("{{%- endmacro -%}}");
    table("check_kind", |[enabled, full, native]| {
        format!("{:?}", match select_check(enabled, full, native) {
            CheckKind::Other => "other",
            CheckKind::Registered => "registered",
            CheckKind::MissingFeatures => "missing_features",
        })
    });
    table("repository", |[pr, supplied, valid]| accepts_repository(pr, supplied, valid).to_string());
    // Copier supplies the string and Jinja evaluates the lexical observation.
    println!("{}", r#"{%- set repository_pattern = '^[A-Za-z0-9][A-Za-z0-9_.-]*/(?:[.]github|[A-Za-z0-9][A-Za-z0-9_.-]*)\\Z' -%}"#);
    table("channel", |[allow_pin, pinned, named, exact]| {
        accepts_channel(allow_pin, pinned, named, exact).to_string()
    });
    table("override", |[selected, organization, valid]| {
        accepts_override(selected, organization, valid).to_string()
    });
    table("use_override", |[has_override]| effective_channel(has_override).to_string());
    crate::template_admission::emit();
}
