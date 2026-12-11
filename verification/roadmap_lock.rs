use super::*;

verus! {
pub fn roadmap_action(checkout: bool, owner_id: u64, repo_id: u64) -> (accepted: bool)
    ensures accepted == (if checkout { owner_id == 44036562 && repo_id == 197814629 }
                          else { owner_id == 359866493 && repo_id == 1467658410 }),
{
    if checkout { owner_id == 44036562 && repo_id == 197814629 }
    else { owner_id == 359866493 && repo_id == 1467658410 }
}
}
