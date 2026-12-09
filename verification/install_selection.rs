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
enum Page { Advance, Finish, Reject }

fn page(next: bool, done: bool) -> (action: Page)
    requires !(next && done),
    ensures (action is Advance) == next, (action is Finish) == done,
        (action is Reject) == (!next && !done),
{
    if next { Page::Advance } else if done { Page::Finish } else { Page::Reject }
}

#[derive(Clone, Copy)]
enum Receipt { Retain, Replace, Withdraw }

fn receipt(verified: bool, dynamic: bool) -> (action: Receipt)
    ensures (action is Retain) == !verified, (action is Replace) == (verified && dynamic),
        (action is Withdraw) == (verified && !dynamic),
{
    if !verified { Receipt::Retain } else if dynamic { Receipt::Replace } else { Receipt::Withdraw }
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

enum Recipe { Pinned, Fixed, Resolve }

fn recipe(pinned: bool, fixed: bool, override_supplied: bool) -> (source: Recipe)
    ensures
        (source is Pinned) == pinned,
        (source is Fixed) == (!pinned && fixed && !override_supplied),
        (source is Resolve) == (!pinned && (!fixed || override_supplied)),
{
    if pinned { Recipe::Pinned }
    else if fixed && !override_supplied { Recipe::Fixed }
    else { Recipe::Resolve }
}

enum ExecutableSource { Verified, Ambient }

fn executable_source(has_verified_path: bool) -> (source: ExecutableSource)
    ensures
        (source is Verified) == has_verified_path,
        (source is Ambient) == !has_verified_path,
{
    if has_verified_path { ExecutableSource::Verified } else { ExecutableSource::Ambient }
}

// Independently state each user-visible boundary, including override of a disabled tool.
fn boundary_expectations() {
    let linux = platform_fields(Platform::Linux).unwrap();
    let mac = platform_fields(Platform::Mac).unwrap();
    assert(linux.seed == 2 && linux.linux == 2 && linux.macos == 3);
    assert(mac.seed == 3 && mac.linux == 3 && mac.macos == 2);
    let stable = channel(true, true, false);
    let tag = channel(false, true, true);
    let invalid = channel(false, true, false);
    let unsafe_text = channel(false, false, true);
    let pinned = recipe(true, true, false);
    let fixed = recipe(false, true, false);
    let missing = recipe(false, false, false);
    let requested = recipe(false, true, true);
    assert(stable is Use && tag is Use && invalid is Invalid && unsafe_text is Unsafe);
    assert(pinned is Pinned && fixed is Fixed && missing is Resolve && requested is Resolve);
    let observed = selection(true, false);
    assert(observed is Disabled);
    let observed = selection(true, true);
    assert(observed is Disabled);
    let observed = selection(false, false);
    assert(observed is Configured);
    let observed = selection(false, true);
    assert(observed is Override);
    let observed = platform(true, false);
    assert(observed is Linux);
    let observed = platform(false, true);
    assert(observed is Mac);
    let observed = platform(false, false);
    assert(observed is Unsupported);
    let observed = page(true, false);
    assert(observed is Advance);
    let observed = page(false, true);
    assert(observed is Finish);
    let observed = page(false, false);
    assert(observed is Reject);
    let observed = receipt(false, true);
    assert(observed is Retain);
    let observed = receipt(false, false);
    assert(observed is Retain);
    let observed = receipt(true, true);
    assert(observed is Replace);
    let observed = receipt(true, false);
    assert(observed is Withdraw);
    let observed = executable_source(true);
    assert(observed is Verified);
    let observed = executable_source(false);
    assert(observed is Ambient);
}
}

#[verifier::external]
fn check_executable_binding() {
    // The product check compares the entire shipped projection and runs both consumers.
    let projection = include_str!("../.chrono-harness/install-policy.sh");
    assert!(projection.starts_with("# Generated by verification/install_selection.rs."));
    let self_host = include_str!("../.chrono-harness/install-tools.sh");
    let template = include_str!("../scaffold/.chrono-harness/{%include'render-tools.jinja'%}.jinja");
    let lookup_and_verify = r#"    executable=$(mise -C "$work" which "$command")
    verify "$executable" "${expected#sha256:}"
"#;
    let record = r#"    record_verified_executable "$command" "$executable"
"#;
    let bind = r#"    select_executable "$name"
    ln -sfn "$selected" "$program"
"#;
    for (name, source, before_record, after_record) in [
        ("self-host installer", self_host, "", ""),
        ("Copier installer", template, "{% if render.registered_check -%}\n", "{% endif -%}\n"),
    ] {
        let selection = format!("{lookup_and_verify}{before_record}{record}{after_record}done < \"$work/checksums\"\n");
        let (_, rest) = source.split_once(&selection).unwrap_or_else(|| {
            panic!("{name} must record the path of the checked executable under its command");
        });
        assert!(rest.contains(bind), "{name} must bind the path returned by the shared selection");
    }

    let checks = include_str!("../tests/check.sh");
    let cases = include_str!("../tests/test_install.py");
    assert!(checks.lines().any(|line| line.starts_with("uv run ") && line.ends_with(
        r#" python tests/test_install.py "$stage/install-channels" "$stage/test-git" "$stage/default""#,
    )), "product check must pass the default render to the installer cases");
    let (_, cases) = cases.split_once("\nif __name__ == \"__main__\":\n").expect("missing installer test entry");
    assert!(cases.contains("exercise(Path(sys.argv[3]).resolve(), Path(work), pinned=True, registered=True)"));
    assert!(cases.contains("\".chrono-harness/install-tools.sh\","));
    assert!(cases.contains("exercise(host, area, pinned=False, self_host=True)"));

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

#[verifier::external]
pub fn emit() {
    check_deployed_recipes();
    check_executable_binding();
    boundary_expectations();
    println!("# Generated by verification/install_selection.rs. Used before any tool is installed.");
    // Lexical observations come from POSIX case and the same anchored regular expression as the CLI.
    println!(r#"validate_override() {{
    case "$1" in
        stable|preview) observed=named ;;
        *[!A-Za-z0-9.-]*|'') observed=unsafe ;;
        *)
            if printf '%s\n' "$1" | grep -Eq '^v[0-9]+[.][0-9]+[.][0-9]+(-[A-Za-z0-9-]+([.][A-Za-z0-9-]+)*)?$'; then
                observed=exact
            else
                observed=invalid
            fi ;;
    esac
    case "$observed" in"#);
    for (name, named, safe, exact) in [("named",true,true,false), ("unsafe",false,false,false),
        ("exact",false,true,true), ("invalid",false,true,false)] {
        let action = match channel(named, safe, exact) {
            Override::Use => "return 0",
            Override::Unsafe => "fail 'Invalid CHRONO_TOOL_CHANNEL.'",
            Override::Invalid => "fail 'CHRONO_TOOL_CHANNEL expects stable, preview or an exact v tag.'",
        };
        println!("        {name}) {action} ;;");
    }
    println!("    esac\n}}");
    // The Shell/mise boundary supplies the quoted disabled-tool observation and override presence.
    println!(r#"select_tool() {{
    case "$disabled" in *\"http:$1\"*) disabled_tool=1 ;; *) disabled_tool=0 ;; esac
    case "$disabled_tool:${{CHRONO_TOOL_CHANNEL+x}}" in"#);
    for disabled in [false,true] {
        for supplied in [false,true] {
            let command = match selection(disabled, supplied) {
                Selection::Disabled => "return 1",
                Selection::Configured => "selector=$2",
                Selection::Override => "selector=$CHRONO_TOOL_CHANNEL",
            };
            println!("        {}:{}) {command} ;;", u8::from(disabled), if supplied {"x"} else {""});
        }
    }
    println!("    esac\n    case \"$selector\" in");
    for (pattern, is_pinned) in [("pinned",true), ("*",false)] {
        println!("        {pattern}) dynamic={} ;;", u8::from(!matches!(recipe(is_pinned, false, false), Recipe::Pinned)));
    }
    println!("    esac\n}}");
    println!(r#"select_recipe() {{
    has_fixed=0
    if [ -n "$fixed_pins" ] && grep -Fqx "[tools.\"http:$command\"]" "$fixed_pins"; then
        has_fixed=1
    fi
    case "$dynamic:$has_fixed:${{CHRONO_TOOL_CHANNEL+x}}" in"#);
    for dynamic in [false, true] {
        for fixed in [false, true] {
            for supplied in [false, true] {
                let command = match recipe(!dynamic, fixed, supplied) {
                    Recipe::Pinned => r#"source=$config_dir/chrono-harness.toml"#,
                    Recipe::Fixed => r#"source=$manifest"#,
                    Recipe::Resolve => r#"resolve_dynamic; source=$manifest"#,
                };
                println!("        {}:{}:{}) {command} ;;", u8::from(dynamic), u8::from(fixed),
                         if supplied { "x" } else { "" });
            }
        }
    }
    println!("    esac\n}}");
    println!("select_platform() {{\n    case \"$1\" in");
    for (name, linux, mac) in [("Linux-x86_64",true,false), ("Darwin-arm64",false,true), ("*",false,false)] {
        match platform_fields(platform(linux, mac)) {
            Some(f) => println!("        {name}) platform={}; asset={}; seed_sha=${}; other_platform={} ;;",
                f.key, f.asset, f.seed, f.other),
            None => println!("        {name}) fail 'Unsupported installation platform.' ;;"),
        }
    }
    println!("    esac\n}}");
    println!("order_checksums() {{\n    case \"$1\" in");
    for kind in [Platform::Linux, Platform::Mac] {
        let f=platform_fields(kind).unwrap();
        println!("        {}) linux=${}; macos=${} ;;", f.key, f.linux, f.macos);
    }
    println!("    esac\n}}");
    // The resolver's original stdout is the discriminator. Failure from the resolver is propagated by its caller.
    println!("more_release_pages() {{\n    case \"$1\" in");
    for (state, next, done) in [("next",true,false), ("done",false,true), ("*",false,false)] {
        let result=match page(next, done) {
            Page::Advance => "return 0",
            Page::Finish => "return 1",
            Page::Reject => "fail \"Unexpected release page state: $1\"",
        };
        println!("        {state}) {result} ;;");
    }
    println!("    esac\n}}");
    println!("accept_checksum() {{\n    if [ \"$1\" = \"$2\" ]; then");
    for valid in [true, false] {
        match receipt(valid, false) {
            Receipt::Retain => println!("        fail \"SHA-256 mismatch for $3\""),
            Receipt::Replace | Receipt::Withdraw => println!("        return 0"),
        }
        if valid { println!("    else"); }
    }
    println!("    fi\n}}");
    println!(r#"record_verified_executable() {{
    printf '%s' "$2" > "$work/$1.path"
}}
select_executable() {{
    if [ -f "$work/$1.path" ]; then"#);
    for has_verified_path in [true, false] {
        match executable_source(has_verified_path) {
            ExecutableSource::Verified => println!(r#"        # The path ends in the command basename, so command substitution preserves it.
        selected=$(cat "$work/$1.path")"#),
            ExecutableSource::Ambient => println!(r#"        selected=$(mise which "$1")"#),
        }
        if has_verified_path { println!("    else"); }
    }
    println!("    fi\n}}");
    println!(r#"publish_selection() {{
    # $1 is the staged selection, $2 the mv destination, $3 the file to remove.
    # Installation, digest and path failures keep the previous file by exiting before this call.
    if [ -s "$1" ]; then"#);
    for dynamic in [true,false] {
        match receipt(true,dynamic) {
            Receipt::Replace => println!("        mv -f \"$1\" \"$2\""),
            Receipt::Withdraw => println!("        rm -f \"$3\""),
            Receipt::Retain => (),
        }
        if dynamic { println!("    else"); }
    }
    println!("    fi\n}}");
}
