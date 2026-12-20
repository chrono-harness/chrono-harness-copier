use vstd::prelude::*;

#[path = "../tests/install_selection.rs"]
mod tests;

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

/// Project the installer's verified catalog columns into the registered profiles.
// verus-boundary 28ba133b9e6df6ff5eaefef9311bbbe7e2dcb995776d09000b3cbbc82005016d Print platform_fields as installer digest columns after fixture checks.
#[verifier::external]
pub(crate) fn emit_digest_columns() {
    tests::check_deployed_recipes();
    tests::check_install_requests();
    println!("{{%- set digest_column = {{");
    for platform in [Platform::Linux, Platform::Mac] {
        let fields = platform_fields(platform);
        println!("    '{}': {},", fields.asset, fields.seed);
    }
    println!("}} -%}}");
}
