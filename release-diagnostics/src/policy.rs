//! Coordinates use CPython bytecode positions when its interpreter supplies them.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub fn valid_span(start: usize, end: usize, lines: usize) -> (valid: bool)
    ensures valid == (0 < start && start <= end && end <= lines),
{
    0 < start && start <= end && end <= lines
}

pub fn source_columns(supported: bool, multiline: bool, left: usize, right: usize) -> (columns: Option<(usize, usize)>)
    ensures
        columns == if supported && (multiline || left <= right) { Some((left, right)) } else { None },
{
    if supported && (multiline || left <= right) { Some((left, right)) } else { None }
}

pub fn child_exit(exit: Option<i32>, signal: Option<i32>) -> (code: i32)
    requires match signal { Some(value) => 0 <= value < 128, None => true },
    ensures code as int == match exit { Some(value) => value as int, None => match signal {
        Some(value) => 128 + value, None => 1
    } },
{
    match exit { Some(value) => value, None => match signal {
        Some(value) => 128 + value, None => 1
    } }
}
}
