//! 人在附着空间里：看到什么方块、跟着谁走、怎么上下、被撞到怎么让开。
//!
//! 每帧的次序：
//!
//! 1. 宿主按 [`Rider::current`] 选视图：在空间里用 [`SpaceView`]，否则用主世界的视图，
//!    交给 [`mw_player::Player::update`] 走路。此时玩家坐标是所在格子的坐标。
//! 2. 宿主算好各空间这一刻的姿态，连同附近的空间交给 [`Rider::update`]。它把人从扫过来的
//!    方块里推开，决定要不要换空间，需要时把玩家换到新的坐标里。
//! 3. 用 [`Rider::camera`] 取外层世界里的镜头去画。
//!
//! 本包只改传入的玩家，不写方块、不推进姿态、不读输入。被夹住时只报告，怎么罚由宿主定。
//! 单机的接法见 `mw-play` 的 `spaces` 模块。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod cabin;
mod cabin_probe;
mod cabin_walk;
mod convert;
mod footing;
mod ground;
mod habitat;
mod habitat_constraint;
mod habitat_pose;
mod habitat_rider;
mod habitat_walk;
mod push;
mod rider;
mod ring;
mod ring_decode;
mod ring_save;
mod view;

pub use cabin::{leave_cabin_mover, step_cabin_occupant, CabinDeck, CabinOccupant, OccupantMode};
pub use cabin_walk::{step_cabin_player, step_cabin_player_with_overrides};
pub use footing::Footing;
pub use habitat::{
    resolve_player_surface, step_ring_point, step_rotating_point, zone_at, SurfaceContactInput,
};
pub use habitat_constraint::{
    ring_force_source, ConstraintKind, ForceSource, HabitatContact, SurfaceConstraint,
};
pub use rider::{Nearby, Outcome, Rider};
pub use ring::{decode_ring, encode_ring, ring_shape_of, Ring};
pub use ring_decode::decode_ring_state;
pub use ring_save::{
    encode_ring_state, legacy_ring_recovery, legacy_ring_recovery_for, LegacyRecovery,
    LegacyRecoveryReason, RingDecodeError, RingSaveState, SavedRingPlayer, RING_NOTE_VERSION,
};
pub use view::SpaceView;
