use vstd::prelude::*;

verus! {

#[derive(Clone, Copy)]
pub(crate) enum Selection { Disabled, Configured, Override }

pub(crate) fn selection(disabled: bool, has_override: bool) -> (action: Selection)
    ensures (action is Disabled) == disabled,
        (action is Configured) == (!disabled && !has_override),
        (action is Override) == (!disabled && has_override),
{
    if disabled { Selection::Disabled }
    else if has_override { Selection::Override }
    else { Selection::Configured }
}

pub(crate) fn use_receipt(pins_match: bool, request_matches: bool) -> (use_record: bool)
    ensures use_record == (pins_match && request_matches),
{
    pins_match && request_matches
}

#[derive(Clone, Copy)]
enum Platform { Linux, Mac }

struct PlatformFields {
    key: &'static str,
    asset: &'static str,
    seed: u8,
}

fn platform_fields(p: Platform) -> (f: PlatformFields)
    ensures
        p is Linux ==> f.key@ == "linux-x64"@ && f.asset@ == "linux-x86_64"@ && f.seed == 2,
        p is Mac ==> f.key@ == "macos-arm64"@ && f.asset@ == "macos-aarch64"@ && f.seed == 3,
{
    match p {
        Platform::Linux => PlatformFields { key: "linux-x64", asset: "linux-x86_64", seed: 2 },
        Platform::Mac => PlatformFields { key: "macos-arm64", asset: "macos-aarch64", seed: 3 },
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Override { Use, Unsafe, Invalid }

pub(crate) fn channel(named: bool, safe: bool, exact: bool) -> (out: Override)
    ensures (out is Use) == (named || (safe && exact)),
        (out is Unsafe) == (!named && !safe),
        (out is Invalid) == (!named && safe && !exact),
{
    if named { Override::Use } else if !safe { Override::Unsafe }
    else if exact { Override::Use } else { Override::Invalid }
}

}

#[verifier::external]
fn check_install_requests() {
    let launcher = include_str!("../.chrono-harness/install-tools.sh");
    let template = include_str!("../scaffold/.chrono-harness/{%include'render-tools.jinja'%}.jinja");
    let directory = include_str!("../render-installer-directory.jinja");
    assert!(directory.contains("tools.selected_tools | select('in', tools.catalog) | list"));
    assert!(template.contains(r#"{% include ".chrono-harness/install-tools.sh" -%}"#));
    assert!(launcher.contains(r#"install-mise --host-root . --request-root "$installer" --request request.json"#));
    let workflow = include_str!("../.github/workflows/base-tools.yml");
    let paths: Vec<_> = workflow.lines().filter_map(|line| line.trim().strip_prefix("paths: [")).collect();
    assert_eq!(paths.len(), 2);
    for selection in paths {
        assert!(selection.split(", ").any(|path| path == ".chrono-harness/installer/**"));
    }
    assert!(workflow.contains("os: [ubuntu-24.04, macos-15]"));
    assert!(workflow.contains("- run: mise run harness-setup"));
    let cli = include_str!("../tests/checks/src/main.rs");
    assert!(cli.contains("update::check("));
    let rendered = include_str!("../tests/checks/src/render.rs");
    assert!(rendered.contains("crate::policy::command_list_matches("));
    let updated = include_str!("../tests/checks/src/update.rs");
    assert!(updated.contains(r#"rendered.join(".chrono-harness/installer/request.json")"#));
    let request = include_str!("../scaffold/.chrono-harness/{%include'render-installer-directory.jinja'%}/request.json.jinja");
    assert!(request.contains("render.channel_for(command, tool_versions, tool_install_channels)"));
    assert!(request.contains(r#""bind_receipt_inputs": true"#));
    let selected = include_str!("../scaffold/.config/mise/conf.d/{% import 'render-tools.jinja' as render with context %}{% if render.install %}selected-chrono-harness.toml{% endif %}.jinja");
    assert!(selected.contains("chrono_snapshot = {{ tools.current_receipt"));
    // The host adapter checks the complete rendered expression. Bind its
    // conjunction to the verified selection policy, assuming mise supplies
    // the two file digests.
    let catalog = include_str!("../tool-catalog.jinja");
    assert!(catalog.contains(r#"{% if receipt["_chrono_pins_sha256"] == pins and receipt["_chrono_request_sha256"] == request %}"#));
    assert_eq!([use_receipt(false, false), use_receipt(false, true),
                use_receipt(true, false), use_receipt(true, true)],
               [false, false, false, true]);
    let render_tools = include_str!("../render-tools.jinja");
    assert!(render_tools.contains("set install = policy.setup[not not install_features, not not generate_check, reports, native]"));
    assert!(render_tools.contains("{%- if install -%}install-tools.sh{%- endif -%}"));
    let adapter_directory = include_str!("../render-adapter-directory.jinja");
    assert!(adapter_directory.contains("if strict_host_adapters or render.registered_check"));
    let adapter = include_str!("../scaffold/.chrono-harness/{%include'render-adapter-directory.jinja'%}/host_adapters.rs.jinja");
    assert!(adapter.contains(r#"{% include "scaffold/.chrono-harness/{%include'render-tools.jinja'%}.jinja" %}"#));
    assert!(adapter.contains("set install_hash = script | hash('sha256')"));
}

/// Project the installer's verified catalog columns into the registered profiles.
#[verifier::external]
pub(crate) fn emit_digest_columns() {
    check_deployed_recipes();
    check_install_requests();
    println!("{{%- set digest_column = {{");
    for platform in [Platform::Linux, Platform::Mac] {
        let fields = platform_fields(platform);
        println!("    '{}': {},", fields.asset, fields.seed);
    }
    println!("}} -%}}");
}

/// The two release tables use the same verified platform key, asset and seed column
/// as the installer. The normal Copier render checks the complete set of tool records.
#[verifier::external]
fn check_deployed_recipes() {
    let bootstrap = include_str!("../.chrono-harness/ci/bootstrap.sh");
    let check = include_str!("../.chrono-harness/check-installation.sh");
    let launcher = include_str!("../.chrono-harness/ci/launch-hosted.sh");
    for (entry, operation, recipe) in [
        (bootstrap, "ci-hosted-setup-v1", "ubuntu-packages.json"),
        (check, "check-installation-v1", "installation-checks.json"),
    ] {
        let expected = format!(
            "CHRONO_PUBLIC_SH_ENTRY=$0 exec /bin/sh .chrono-harness/ci/launch-hosted.sh {operation} .chrono-harness/ci/{recipe}"
        );
        assert_eq!(entry.lines().last(), Some(expected.as_str()));
    }
    for (platform, host) in [(Platform::Linux, "Linux x86_64"), (Platform::Mac, "Darwin arm64")] {
        let asset = platform_fields(platform).asset;
        assert!(launcher.contains(&format!("'{host}') platform={asset}")));
    }
    let host = include_str!("../.config/mise/conf.d/chrono-harness.toml");
    assert_eq!(
        include_str!("../.chrono-harness/setup-maintenance.sh").trim_end(),
        include_str!("../scaffold/.chrono-harness/{% import 'render-tools.jinja' as render with context %}{% if render.managed %}setup-maintenance.sh{% endif %}.jinja").trim_end()
    );
    let bootstrap_version = host
        .split_once("[tools.\"http:chrono-host-bootstrap\"]\nversion = \"")
        .expect("missing bootstrap recipe").1
        .split_once('"').expect("missing bootstrap version").0;
    assert!(launcher.contains(&format!(r#"run_release_tool host-bootstrap v{bootstrap_version} "chrono-host-bootstrap-$platform" "$digest" "$@""#)));

    let config = include_str!("../registered-config.jinja");
    let judges = include_str!("../registered-judges.jinja");
    for profile in [config, judges] {
        assert!(profile.lines().any(|line| line == "{%- set digest = policy.digest_column[platform] -%}"));
    }
    assert!(judges.contains("tools.catalog[name][digest]"));
    assert!(config.contains("tools.catalog['chrono-harness'][digest]"));
    let bindings = include_str!("../registered-check.jinja");
    assert!(config.contains("check.bindings") && bindings.contains("for source in binding.inputs"));
    assert!(bindings.contains("\"tool:sh\"") && !bindings.contains("\"input:proof-shell\""));

    let catalog = include_str!("../tool-catalog.jinja");
    let pins = catalog.split_once("{%- macro pins() -%}").expect("missing pins macro").1;
    let actual: Vec<_> = pins.lines().filter(|line| line.contains("checksum =")).collect();
    let mut expected = Vec::new();
    for platform in [Platform::Linux, Platform::Mac] {
        let fields = platform_fields(platform);
        expected.push(format!(
            r#"{} = {{ url = "https://github.com/{{{{ record[0] }}}}/releases/download/v{{{{ record[1] }}}}/{{{{ command }}}}-{}", checksum = "sha256:{{{{ record[{}] }}}}" }}"#,
            fields.key, fields.asset, fields.seed
        ));
    }
    assert_eq!(actual, expected, "Copier's pinned assets differ from the installer's platform policy");

    let task = host.split_once("[tasks.refresh-template-rules]").expect("missing rule refresh task").1;
    let task = task.split("\n[").next().unwrap();
    let (_, run) = task.split_once("run = \"\"\"\n").expect("missing rule refresh commands");
    // set -e propagates a failed publish before the temporary file can replace the installed rules.
    assert_eq!(run.trim_end(), r#"set -eu
snapshot=$(mktemp -d .chrono-harness/.published-rules.XXXXXXXX)
trap 'rm -rf "$snapshot"' EXIT
chrono-instructions publish-rules > "$snapshot/published-rules.json"
chrono-instructions publish-rules --locale en > "$snapshot/published-rules.en.json"
mv "$snapshot"/*.json .chrono-harness/
""""#);
}
