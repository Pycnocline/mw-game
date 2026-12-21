//! 分区排队与借用：网络忙不过来时排队变慢，不拒绝接入。
//!
//! 本包只管“哪个分区的哪条请求在哪一刻做完”，不认识世界、物品和电。分区怎么划、
//! 模块换算成多少算力、请求花多少份、缓存是否命中，都由调用方决定。设计见
//! `docs/design/foundation/breathing-network.md`。
//!
//! # 时间与确定性
//!
//! - 一刻固定 [`TICK_MS`] 毫秒游戏时间，不读墙钟。[`Scheduler::advance`] 处理到给定时刻为止
//!   的全部刻边界，怎样分步结果都一致。
//! - 调用方在某一时刻改动调度器（提交、撤销、改容量）之前，先把它推进到该时刻。改动从下一个
//!   刻边界起生效。
//! - 队列里没有能推进的请求时 [`Scheduler::next_event_ms`] 返回 `None`，闲置不花时间。
//!
//! # 一刻里发生什么
//!
//! 1. 每个有积压的分区先用自己的算力：按 [`Priority`]，同档按提交先后。
//! 2. 仍有积压的分区向相邻分区借本刻剩下的算力，只借一跳，受边界口上限约束。
//!    多个分区同时要借时，越久没借到的越先借。
//!
//! 单个请求每刻最多得到它所在分区的 [`Capacity::per_request`] 份。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod load;
mod queue;
mod save;
mod scheduler;
mod tick;

pub use load::{Limit, Load, WINDOW_TICKS};
pub use save::RestoreError;
pub use scheduler::Scheduler;

/// 一刻的游戏时间，毫秒。
pub const TICK_MS: u64 = 50;

/// 分区编号。由调用方给出，划分没变时应保持稳定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ZoneId(pub u32);

/// 排队的优先级，靠前的先做。玩家手动操作不进队列。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// 保电。
    Protected,
    /// 普通自动化。
    Normal,
    /// 后台，例如补货和整理。
    Background,
}

/// 一个分区每刻能做多少。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capacity {
    /// 每刻算力份数。
    pub units: u32,
    /// 单个请求每刻最多得到的份数。为 0 时按 1 处理。
    pub per_request: u32,
    /// 可同时占用的调度位。
    pub slots: u32,
}

/// 一条排队的请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// 调用方的标识。同一标识同时只能有一条。
    pub key: u64,
    /// 总花费份数。为 0 时按 1 处理。
    pub cost: u32,
    /// 优先级。
    pub class: Priority,
    /// 是否占一个调度位。位从开始做起占用，直到 [`Scheduler::release`] 或撤销。
    pub slot: bool,
}

/// 两个分区之间的边界口。借用是双向的。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boundary {
    /// 一端。
    pub a: ZoneId,
    /// 另一端。
    pub b: ZoneId,
    /// 每刻借用上限。
    pub units: u32,
    /// 断开的边界口不借用。
    pub open: bool,
}

/// 一条做完的请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Done {
    /// 请求标识。
    pub key: u64,
    /// 做完时所在分区。
    pub zone: ZoneId,
    /// 做完的游戏时刻。
    pub at_ms: u64,
}
