// verus-boundary b2ac69a9f09032160fdbc14bf0307a10c700f445fed65fbf842405f2475d0f48 PyO3 supplies the extension module linker flags.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
