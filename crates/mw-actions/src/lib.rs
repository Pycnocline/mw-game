//! 编排层：把一个玩家操作拆给若干领域，核对后一次性应用。
//!
//! 本包只做通用机器：操作表（[`table`]）、合并核对（[`merge`]）、触达与视线
//! （[`reach`]）和按表驱动的 [`run`]。领域包的具体视图与暂存差量由 [`Wiring`]
//! 的实现者提供；`Views` 与 `Stages` 此处保持泛型，每个领域一个字段的具体结构
//! 在 B1–B4（`mw-mod-player`、`mw-mod-terrain`、`mw-mod-containers`、
//! `mw-mod-drops` v2）合入后的接线 PR 中加入。本 PR 不依赖任何领域包。
//!
//! 全部函数都是纯函数：不读时钟、不写状态，毫秒数由 [`Request::now_ms`] 传入。
#![deny(missing_docs)]

pub mod merge;
pub mod reach;
mod request;
mod run;
pub mod table;

pub use merge::{merge, Lookup, Merged, Part};
pub use request::{Action, ContainerOp, HandoffKind, InvOp, OpKind, Outcome, Request};
pub use run::{run, Wiring};
pub use table::{spec, OpSpec};
