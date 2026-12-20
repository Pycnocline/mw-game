//! 编排层：把一个玩家操作拆给若干领域，核对后一次性应用。
//!
//! 本包的通用机器：操作表（[`table`]）、合并核对（[`merge`]）、触达与视线
//! （[`reach`]）和按表驱动的 [`run`]。其中 `Views` 与 `Stages` 保持泛型，
//! 由 [`Wiring`] 的实现者提供。
//!
//! 具体接线在 [`base`]：玩家、地形、容器、掉落四个域，每个域一个字段，
//! 后续波次只加字段与操作。
//!
//! 全部函数都是纯函数：不读时钟、不写状态，毫秒数由 [`Request::now_ms`] 传入。
#![deny(missing_docs)]

pub mod base;
pub mod merge;
pub mod reach;
mod request;
mod run;
pub mod table;

pub use merge::{merge, Lookup, Merged, Part};
pub use request::{Action, ContainerOp, HandoffKind, InvOp, OpKind, Outcome, Request};
pub use run::{run, Wiring};
pub use table::{spec, OpSpec};
