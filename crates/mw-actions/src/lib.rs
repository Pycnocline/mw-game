//! 编排层：把一个玩家操作拆给若干领域，核对后一次性应用。
//!
//! 本包的通用机器：操作表（[`table`]）、合并核对（[`merge`]）、触达与视线
//! （[`reach`]）和按表驱动的 [`run`]。其中 `Views` 与 `Stages` 保持泛型，
//! 由 [`Wiring`] 的实现者提供。
//!
//! 具体接线在 [`base`]：玩家、地形、容器、掉落四个域，每个域一个字段，
//! 后续波次只加字段与操作。
//!
//! 生命与世界类操作（开门、睡觉、死亡遗物、进食、受伤、推进）在 [`life`]：
//! 与 [`base`] 并列，组合基础四域并加入体征、饮食、环境三个域，不改基础五个操作。
//!
//! 系统发起的吸取动作（吸物箱）在 [`vacuum`]：只用基础四域里的掉落与容器两域。
//!
//! 全部函数都是纯函数：不读时钟、不写状态，毫秒数由 [`Request::now_ms`] 传入。
#![deny(missing_docs)]

pub mod base;
pub mod enchant;
pub mod factory;
pub mod life;
pub mod merge;
pub mod reach;
mod request;
mod run;
pub mod table;
pub mod vacuum;

pub use base::brk::{BREAK_NO_DROP, BREAK_TO_GROUND};
pub use base::throw::{encode_aim, FROM_CURSOR, FROM_HELD};
pub use merge::{merge, merge_allowed, Lookup, Merged, Part};
pub use mw_world::LOOK_NONE;
pub use request::{Action, ContainerOp, HandoffKind, InvOp, OpKind, Outcome, Request};
pub use run::{run, Wiring};
pub use table::{spec, OpSpec};
