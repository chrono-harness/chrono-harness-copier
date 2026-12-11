#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Outcome { Resolved, ClientError, DriverError }

pub fn accepted(expected: Outcome, observed: Outcome, peer_exit: Option<i64>) -> (ok: bool)
    ensures ok == (expected == observed && peer_exit == Some(if expected is Resolved { 0i64 } else { 2i64 })),
{
    match (expected, observed) {
        (Outcome::Resolved, Outcome::Resolved) => matches!(peer_exit, Some(0)),
        (Outcome::ClientError, Outcome::ClientError) |
        (Outcome::DriverError, Outcome::DriverError) => matches!(peer_exit, Some(2)),
        _ => false,
    }
}
}
