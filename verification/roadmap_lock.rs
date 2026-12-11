use super::*;

verus! {
#[derive(Clone, Copy)]
pub enum RoadmapAction { Checkout, GithubScript, HostRelease }

pub fn roadmap_action(action: RoadmapAction, owner_id: u64, repo_id: u64) -> (accepted: bool)
    ensures accepted == match action {
        RoadmapAction::Checkout => owner_id == 44036562 && repo_id == 197814629,
        RoadmapAction::GithubScript => owner_id == 44036562 && repo_id == 205262760,
        RoadmapAction::HostRelease => owner_id == 359866493 && repo_id == 1467658410,
    },
{
    match action {
        RoadmapAction::Checkout => owner_id == 44036562 && repo_id == 197814629,
        RoadmapAction::GithubScript => owner_id == 44036562 && repo_id == 205262760,
        RoadmapAction::HostRelease => owner_id == 359866493 && repo_id == 1467658410,
    }
}
}
