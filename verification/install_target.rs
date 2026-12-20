use vstd::prelude::*;

verus! {
enum Projection { Selection, Delivery, Invalid }

fn projection(selection: bool, delivery: bool) -> (choice: Projection)
    ensures
        (choice is Selection) == selection,
        (choice is Delivery) == (!selection && delivery),
        (choice is Invalid) == (!selection && !delivery),
{
    if selection { Projection::Selection }
    else if delivery { Projection::Delivery }
    else { Projection::Invalid }
}

// Render tables use most-significant first, release callbacks least-significant first.
fn observation(row: usize, width: usize, bit: usize, reverse: bool) -> (value: bool)
    requires width < usize::BITS, bit < width,
    ensures value == ((row & (1usize << (if reverse { width - bit - 1 } else { bit as int }))) != 0),
{
    let shift = if reverse { width - bit - 1 } else { bit };
    row & (1usize << shift) != 0
}
}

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

// verus-boundary fc8daf9f93a706f049b935ddd42bf51b272a64b1c2a986fb8f436772486ec73a Read process arguments and dispatch the verified projection to stdout.
#[verifier::external]
fn main() {
    let arg = std::env::args().nth(1);
    match projection(arg.as_deref() == Some("--render-selection"), arg.as_deref() == Some("--delivery")) {
        Projection::Selection => render_selection::emit(),
        Projection::Delivery => delivery::emit(),
        Projection::Invalid => std::panic!("expected --render-selection or --delivery"),
    }
}
