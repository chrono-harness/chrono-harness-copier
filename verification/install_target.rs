use vstd::prelude::verus;

#[path = "../tests/checks/src/policy.rs"]
mod update_policy;
#[path = "../release-diagnostics/src/policy.rs"]
mod release_diagnostic_policy;
mod delivery;
mod install_selection;
mod roadmap_lock;
#[path = "../tests/roadmap/src/policy.rs"]
mod roadmap_test_policy;
mod render_selection;
mod template_admission;

#[verifier::external]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--render-selection") => render_selection::emit(),
        Some("--delivery") => delivery::emit(),
        _ => panic!("expected --render-selection or --delivery"),
    }
}
