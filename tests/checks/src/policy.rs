//! Shared acceptance decision for the actual merged guide.
#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub fn preserves_append(merged: &[u8], incoming: &[u8], note: &[u8]) -> (accepted: bool)
    ensures accepted == (merged@ == incoming@ + note@),
{
    if incoming.len() > merged.len() || merged.len() - incoming.len() != note.len() {
        return false;
    }
    let mut i=0usize;
    while i<merged.len()
        invariant i <= merged.len(), incoming.len() <= merged.len(), merged.len() - incoming.len() == note.len(),
            forall|j:int| 0 <= j < i ==> #[trigger] merged@[j] == (incoming@ + note@)[j],
        decreases merged.len() - i,
    {
        let expected=if i < incoming.len() { incoming[i] } else {note[i - incoming.len()]};
        if merged[i] != expected {
            assert(merged@[i as int] != (incoming@ + note@)[i as int]);
            return false;
        }
        i += 1;
    }
    proof { assert(merged@ =~= incoming@ + note@); }
    true
}
/// For a conflicting edit the merge must refuse; clean cases must preserve all bytes.
pub fn accepts_merge(expect_conflict: bool, observed_conflict: bool, preserved: bool) -> (accepted: bool)
    ensures accepted == ((expect_conflict && observed_conflict)
                      || (!expect_conflict && !observed_conflict && preserved)),
{
    if expect_conflict { observed_conflict } else { !observed_conflict && preserved }
}

pub fn continue_after(code:u8)->(result:Result<(),u8>)
    ensures result == if code==0 {Ok(())} else {Err(code)},
{if code==0 {Ok(())} else {Err(code)}}

pub fn acquire_lease(managed:bool,actions:bool,checkout:bool,physical:bool)->(lease:bool)
    ensures lease == (!managed && !actions && checkout && physical),
{!managed && !actions && checkout && physical}
pub fn maintain_exit(native:u8, report:u8) -> (result:u8)
    ensures result == if report != 0 { report } else { native },
{ if report != 0 { report } else { native } }

fn equal_command(a:&[u8],b:&[u8])->(matches:bool)
    ensures matches == (a@ == b@),
{
    if a.len()!=b.len(){return false;}
    let mut i=0usize;
    while i<a.len()
        invariant i<=a.len(),a.len()==b.len(),forall|j:int| 0<=j<i ==> #[trigger] a@[j]==b@[j],
        decreases a.len()-i,
    {
        if a[i]!=b[i]{return false;}i+=1;
    }
    proof {assert(a@ =~= b@);} true
}
/// Locate the first supplied host role with exactly the requested name.
pub fn render_argument_slot(names: &[&[u8]], name: &[u8]) -> (slot: Option<usize>)
    ensures
        match slot {
            Some(i) => i < names.len() && names@[i as int]@ == name@
                && forall|j: int| 0 <= j < i ==> #[trigger] names@[j]@ != name@,
            None => forall|j: int| 0 <= j < names.len() ==> #[trigger] names@[j]@ != name@,
        },
{
    let mut i = 0usize;
    while i < names.len()
        invariant i <= names.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] names@[j]@ != name@,
        decreases names.len() - i,
    {
        if equal_command(names[i], name) { return Some(i); }
        i += 1;
    }
    None
}
pub fn command_list_matches(actual:&[Vec<u8>],expected:&[Vec<u8>])->(matches:bool)
    ensures matches == (actual.len()==expected.len() && forall|i:int| 0<=i<actual.len() ==> #[trigger] actual@[i]@ == expected@[i]@),
{
    if actual.len()!=expected.len(){return false;}
    let mut i=0usize;
    while i<actual.len()
        invariant i<=actual.len(),actual.len()==expected.len(),forall|j:int| 0<=j<i ==> #[trigger] actual@[j]@ == expected@[j]@,
        decreases actual.len()-i,
    {
        if !equal_command(actual[i].as_slice(),expected[i].as_slice()){return false;}i+=1;
    }
    true
}

}
