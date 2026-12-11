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

#[derive(Clone, Copy)]
enum Platform { Linux, Mac, Unsupported }

fn platform(linux: bool, mac: bool) -> (p: Platform)
    requires !(linux && mac),
    ensures (p is Linux) == linux, (p is Mac) == mac, (p is Unsupported) == (!linux && !mac),
{
    if linux { Platform::Linux } else if mac { Platform::Mac } else { Platform::Unsupported }
}

struct PlatformFields {
    key: &'static str,
    other: &'static str,
    asset: &'static str,
    seed: u8,
    linux: u8,
    macos: u8,
}

// Arguments 2 and 3 are Linux/macOS seed digests at startup, and current/other
// checksums when serializing the host-independent selection.
fn platform_fields(p: Platform) -> (f: Option<PlatformFields>)
    ensures
        f.is_some() == !(p is Unsupported),
        p is Linux ==> f.unwrap().key@ == "linux-x64"@ && f.unwrap().other@ == "macos-arm64"@
            && f.unwrap().asset@ == "linux-x86_64"@ && f.unwrap().seed == 2
            && f.unwrap().linux == 2 && f.unwrap().macos == 3,
        p is Mac ==> f.unwrap().key@ == "macos-arm64"@ && f.unwrap().other@ == "linux-x64"@
            && f.unwrap().asset@ == "macos-aarch64"@ && f.unwrap().seed == 3
            && f.unwrap().linux == 3 && f.unwrap().macos == 2,
{
    match p {
        Platform::Linux => Some(PlatformFields { key: "linux-x64", other: "macos-arm64",
            asset: "linux-x86_64", seed: 2, linux: 2, macos: 3 }),
        Platform::Mac => Some(PlatformFields { key: "macos-arm64", other: "linux-x64",
            asset: "macos-aarch64", seed: 3, linux: 3, macos: 2 }),
        Platform::Unsupported => None,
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
    let start = launcher.strip_prefix("#!/bin/sh\n").unwrap();
    assert!(template.lines().any(|line| line == start.trim_end()));
    let recipe = include_str!("../scaffold/.chrono-harness/{%include'render-installer-directory.jinja'%}/mise.toml.jinja");
    assert_eq!(recipe.trim(), r#"{% include ".chrono-harness/installer/mise.toml" -%}"#);
    let request = include_str!("../scaffold/.chrono-harness/{%include'render-installer-directory.jinja'%}/request.json.jinja");
    assert!(request.contains("render.channel_for(command, tool_versions, tool_install_channels)"));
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
        let fields = platform_fields(platform).unwrap();
        println!("    '{}': {},", fields.asset, fields.seed);
    }
    println!("}} -%}}");
}

/// The two release tables use the same verified platform key, asset and seed column
/// as the installer. The normal Copier render checks the complete set of tool records.
#[verifier::external]
fn check_deployed_recipes() {
    let host_bootstrap = include_str!("../.chrono-harness/ci/bootstrap.sh");
    // Actions expects one directory per line after the installer succeeds.
    let (_, export) = host_bootstrap.split_once("sh .chrono-harness/install-tools.sh\n")
        .expect("bootstrap must install before exporting its tool directories");
    assert_eq!(export, r#"printf '%s\n' "$stage" >> "$GITHUB_PATH"
mise bin-paths >> "$GITHUB_PATH"
"#);

    let config = include_str!("../registered-config.jinja");
    let judges = include_str!("../registered-judges.jinja");
    for profile in [config, judges] {
        assert!(profile.lines().any(|line| line == "{%- set digest = policy.digest_column[platform] -%}"));
    }
    assert!(judges.contains("tools.catalog[name][digest]"));
    assert!(config.contains("tools.catalog['chrono-harness'][digest]"));
    let bindings = include_str!("../registered-check.jinja");
    assert!(config.contains("check.bindings") && bindings.contains("for source in binding.inputs"));
    assert!(config.contains("check.linux_shell") && bindings.contains("[linux_shell]"));

    let catalog = include_str!("../tool-catalog.jinja");
    let pins = catalog.split_once("{%- macro pins() -%}").expect("missing pins macro").1;
    let actual: Vec<_> = pins.lines().filter(|line| line.contains("checksum =")).collect();
    let mut expected = Vec::new();
    for platform in [Platform::Linux, Platform::Mac] {
        let fields = platform_fields(platform).unwrap();
        expected.push(format!(
            r#"{} = {{ url = "https://github.com/{{{{ record[0] }}}}/releases/download/v{{{{ record[1] }}}}/{{{{ command }}}}-{}", checksum = "sha256:{{{{ record[{}] }}}}" }}"#,
            fields.key, fields.asset, fields.seed
        ));
    }
    assert_eq!(actual, expected, "Copier's pinned assets differ from the installer's platform policy");

    let host = include_str!("../.config/mise/conf.d/chrono-harness.toml");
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

