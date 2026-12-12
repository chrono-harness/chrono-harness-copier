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

spec fn lowercase_hex(value: u8) -> bool {
    (48u8 <= value && value <= 57u8) || (97u8 <= value && value <= 102u8)
}

// The release selector only accepts immutable full Git object names.
fn fixed_action_oid(bytes: &[u8]) -> (valid: bool)
    ensures valid == (bytes.len() == 40 && forall|i: int| 0 <= i < bytes.len() ==> lowercase_hex(bytes@[i])),
{
    if bytes.len() != 40 { return false; }
    let mut index = 0usize;
    while index < bytes.len()
        invariant index <= bytes.len(),
            forall|i: int| 0 <= i < index ==> lowercase_hex(bytes@[i]),
        decreases bytes.len() - index,
    {
        let value = bytes[index];
        if !((48u8 <= value && value <= 57u8) || (97u8 <= value && value <= 102u8)) {
            assert(!lowercase_hex(bytes@[index as int]));
            return false;
        }
        index += 1;
    }
    true
}

} // verus!

#[verifier::external]
fn check_installed_release_action() {
    let producer_template = include_str!("../scaffold/.github/workflows/{%if(release_plan)%}release.yml{%endif%}.jinja");
    let installation_step = "{% include 'release-tool-step.jinja' %}";
    let (source, rest) = producer_template.split_once("  build:\n").expect("binary build job");
    let (build, publish) = rest.split_once("  publish:\n").expect("publish job");
    for job in [source, build, publish] {
        assert_eq!(job.matches(installation_step).count(), 1,
                   "each template release job must install the selected publisher");
    }
    let (bootstrap, _) = build.split_once("run: chrono-host-release bind-template-source")
        .expect("binary source binding");
    assert!(bootstrap.contains(installation_step), "install the publisher before binding the source");
    let workflows = [
        include_str!("../.github/workflows/issue-roadmap.yml"),
        include_str!("../.github/workflows/release.yml"),
        include_str!("../.github/workflows/publish-component-action.yml"),
    ];
    let prefix = "uses: chrono-harness/chrono-harness-host-release@";
    let mut selected = None;
    for workflow in workflows {
        let mut refs = workflow.lines().filter_map(|line| line.trim().strip_prefix(prefix)).peekable();
        assert!(refs.peek().is_some(), "missing host-release installation Action");
        for action in refs {
            assert!(fixed_action_oid(action.as_bytes()), "expected a full lowercase Git object name");
            assert_eq!(*selected.get_or_insert(action), action, "deployed host-release versions differ");
        }
    }
}

#[verifier::external]
fn check_roadmap_locale() {
    let adapter = include_str!("../scaffold/.chrono-harness/{%include'render-adapter-directory.jinja'%}/host_adapters.rs.jinja");
    assert_eq!(adapter.matches("{% include 'verification/roadmap_lock.rs' %}").count(), 1);
    let workflow = include_str!("../scaffold/.github/workflows/{%if(manage_roadmap)%}issue-roadmap.yml{%endif%}.jinja");
    assert!(workflow.contains("{% if language == 'en' -%}\nenv:\n  CHRONO_ROADMAP_LANGUAGE: en\n{% endif -%}"));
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
    // rustc dep-info binds the original deployed bytes to this configuration proof.
    let sizes = [
        include_bytes!("../tests/checks/bin/macos-aarch64").len(),
        include_bytes!("../tests/checks/bin/linux-x86_64").len(),
        include_bytes!("../tests/checks/bin/linux-aarch64").len(),
    ];
    assert!(sizes.iter().all(|s| *s > 0));
    let loader = include_str!("../tests/check.sh");
    assert!(loader.contains("tests/checks/bin/$platform"));
    let samples = include_str!("../tests/check_render.py");
    let update = include_str!("../tests/check_update.py");
    assert!(update.contains("from check_render import run"));
    assert!(update.contains("run(__file__)"));
    assert!(samples.contains("os.execv"));
    let cases = include_str!("../tests/checks/src/cases.rs");
    assert!(cases.contains("repository=sample/.github"));
    assert!(cases.contains("repository=sample/.github-extra"));
    assert!(cases.contains("请输入 owner/name"));
    let staging = include_str!("../tests/checks/src/checkout.rs");
    assert!(staging.contains("policy::acquire_lease("));
}

#[verifier::external]
fn check_landing_reader() {
    let workflow = include_str!("../scaffold/.github/workflows/{%if(check_landed_dependencies)%}check-landed-dependency.yml{%endif%}");
    let mut selector = None;
    for source in [
        workflow,
        include_str!("../.github/workflows/copier.yml"),
        include_str!("../.github/workflows/dependency-landing.yml"),
    ] {
        let actions = source.lines().filter_map(|line|
            line.trim().strip_prefix("uses: chrono-harness/chrono-harness-host-release@"));
        assert_eq!(actions.clone().count(), 2);
        for action in actions {
            assert!(fixed_action_oid(action.as_bytes()));
            assert_eq!(*selector.get_or_insert(action), action, "landing tools differ");
        }
    }
    let (checkout, choice) = workflow.split_once("id: report-reader\n        uses: chrono-harness/chrono-harness-ci@")
        .expect("missing pinned landing reader");
    let (revision, steps) = choice.split_once('\n').expect("missing landing check steps");
    assert!(fixed_action_oid(revision.as_bytes()), "landing reader needs a fixed action revision");
    assert!(checkout.contains("ref: ${{ github.workflow_sha }}\n          path: workflow\n          sparse-checkout: .github/landed_report.py\n          sparse-checkout-cone-mode: false"));
    let (_, reader) = steps.split_once("id: check\n").expect("missing landed check");
    let (_, output) = reader.split_once(r#"run: python3 ../workflow/.github/landed_report.py "$BASE" "$CANDIDATE""#)
        .expect("landing reader must use the selected host and its runner");
    assert!(reader.contains("REPORT_READER: ${{ steps.report-reader.outputs.executable }}"));
    let launcher = include_str!("../scaffold/.github/{%if(check_landed_dependencies)%}landed_report.py{%endif%}.jinja");
    assert!(launcher.contains(r#"reader = os.environ.get("REPORT_READER", "chrono-ci")"#));
    assert!(launcher.contains(r#"reader, "landed-report-python-trace", "{{ landed_report_origin }}", __file__"#));
    let integration = include_str!("../tests/test_landed_dependency.py");
    assert!(integration.contains(r#"runpy.run_path(str(script), run_name="__main__")"#));
    assert!(output.contains("if: always()"));
    assert!(output.contains("path: ${{ steps.landing.outputs.paths || 'host/.chrono-harness/state/collection/' }}"));
}

// The render and release samples run from the template checkout. Bind the files
// they exercise to the same immutable bytes the compiler reports for this root.
#[verifier::external]
fn check_sample_inputs() {
    macro_rules! check_file {
        ($path:literal) => {{
            let bytes = std::fs::read($path).expect(concat!("read sample input ", $path));
            assert!(
                bytes.as_slice() == include_bytes!(concat!("../", $path)).as_slice(),
                "sample input differs from the compiled source: {}", $path
            );
        }};
    }

    check_file!(".github/workflows/dependabot-auto-merge.yml");
    check_file!(".github/checkout_landed.py");
    check_file!(".github/recover_landing.py");
    check_file!("scaffold/.github/{% if check_landed_dependencies or release_plan.get(\"kind\") == \"copier\" and release_plan.check.get(\"dependency_landings\") %}landed_dependency.py{% endif %}");
    check_file!(".github/roadmap.cjs");
    check_file!("render-auto-merge-filename.jinja");
    check_file!("verification/compatible_update.py");
    check_file!("tests/fixtures/compatible-update.json");
    check_file!("tests/checks/src/compatible.rs");
    check_file!("scaffold/.github/{%if(manage_roadmap)%}roadmap.cjs{%endif%}");
    check_file!("scaffold/.github/workflows/{%include'render-auto-merge-filename.jinja'%}.jinja");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/plan.py");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/publish.py");
    check_file!("release-diagnostics/build.rs");
    check_file!("release-diagnostics/src/frames.rs");
    check_file!("release-diagnostics/src/lib.rs");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/python/darwin-arm64/release_diagnostics.abi3.so");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/python/linux-aarch64/release_diagnostics.abi3.so");
    check_file!("scaffold/.github/{%if(release_plan)%}release{%endif%}/python/linux-x86_64/release_diagnostics.abi3.so");
    check_file!("tests/roadmap/src/main.rs");
    check_file!("tests/roadmap/contract.wasm");
    check_file!("tests/roadmap.test.cjs");
    check_file!("tests/test_release.py");
    check_file!("tests/checks/src/release_tests.rs");
    check_file!("tests/checks/src/release_tests/landings.rs");
    check_file!("tests/checks/src/release_tests/binaries.rs");
}

#[verifier::external]
pub fn emit() {
    check_sample_inputs();
    boundary_expectations();
    check_roadmap_locale();
    check_installed_release_action();
    check_landing_reader();
    check_repository_validator();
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
