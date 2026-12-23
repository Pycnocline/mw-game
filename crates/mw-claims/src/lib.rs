//! Claim permissions and home travel on caller-supplied game time.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod claims;
mod home;
mod save;
mod team;
pub mod tools_claims_and_homes_later;
pub use home::*;
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type PlayerId = u64;
pub type TeamId = u32;
pub const BASE_QUOTA: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Col {
    pub x: Coord,
    pub z: Coord,
}
impl Col {
    pub fn of(p: BlockPos) -> Self {
        let c = p.chunk();
        Self { x: c.x, z: c.z }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    Other,
    Guest,
    Member,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    View,
    OpenDoor,
    UsePublicTerminal,
    OpenChest,
    UseMachine,
    UseItem,
    Place,
    Break,
}

fn minimum(a: Action) -> Tier {
    match a {
        Action::View => Tier::Other,
        Action::OpenDoor | Action::UsePublicTerminal => Tier::Guest,
        _ => Tier::Member,
    }
}
pub fn tier_allows(t: Tier, a: Action) -> bool {
    t >= minimum(a)
}
/// One claimed chunk column projected into block coordinates for read-only map views.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimRect {
    /// Minimum block X coordinate (`chunk_x * CHUNK_SIZE`).
    pub x: Coord,
    /// Minimum block Z coordinate (`chunk_z * CHUNK_SIZE`).
    pub z: Coord,
    /// Width in blocks along X.
    pub w: i32,
    /// Height in blocks along Z.
    pub h: i32,
    /// Owning team display name.
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flags {
    pub no_hostile_spawn: bool,
    pub use_item_min: Tier,
    pub free_join: bool,
    #[serde(default)]
    pub public: bool,
}
impl Default for Flags {
    fn default() -> Self {
        Self {
            no_hostile_spawn: true,
            use_item_min: Tier::Member,
            free_join: false,
            public: false,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum ClaimError {
    Taken { by: TeamId },
    OverQuota { used: u32, cap: u32 },
    NotInTeam,
    NotOwner,
}
#[derive(Debug, PartialEq, Eq)]
pub enum TeamError {
    AlreadyInTeam,
    NoSuchTeam,
    NotOwner,
    NotMember,
    IsOwner,
    InvalidTier,
    Closed,
    Exhausted,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny(DenyReason),
}
#[derive(Debug, PartialEq, Eq)]
pub enum DenyReason {
    NeedTier { have: Tier, need: Tier },
    ClaimedBy(TeamId),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Team {
    owner: PlayerId,
    name: String,
    flags: Flags,
    #[serde(skip)]
    members: u32,
    #[serde(skip)]
    used: u32,
}

#[derive(Debug, Default)]
pub struct Registry {
    last: TeamId,
    teams: BTreeMap<TeamId, Team>,
    players: BTreeMap<PlayerId, (TeamId, Tier)>,
    claims: BTreeMap<Col, TeamId>,
}
