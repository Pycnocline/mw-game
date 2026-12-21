//! 兑换机后期规则：钱包切换、周期限购与重置倒计时、搜索收藏、任务门槛、余额视图与送货去向。
//!
//! 全部为整数运算，只依赖传入的游戏日与游戏毫秒，不读墙钟；同样输入得到同样结果。
//! 与既有 [`crate::coin`] 的账户、兑换表和 [`crate::quest`] 的账本配合使用。

mod browse;
mod limits;
mod wallet;

pub use browse::*;
pub use limits::*;
pub use wallet::*;

use crate::EntryKind;

/// 兑换机是一级设备。
pub const MACHINE_TIER: u8 = 1;
/// 兑换机不耗电。
pub const MACHINE_POWER_DRAW: u32 = 0;
/// 兑换条目分四个阶段档，对应 `base:exchange_stock_t1` 至 `t4`。
pub const STOCK_TIERS: [u8; 4] = [1, 2, 3, 4];

/// 条目所属的阶段档（一至四）。
pub fn stock_tier(kind: EntryKind) -> u8 {
    match kind {
        EntryKind::Convenience { unlock_stage } => unlock_stage,
        EntryKind::Material { stage } => stage,
    }
}

/// 第 `tier` 档兑换条目的登记 id；档位不在 1 至 4 返回 `None`。
pub fn stock_id(tier: u8) -> Option<&'static str> {
    match tier {
        1 => Some("base:exchange_stock_t1"),
        2 => Some("base:exchange_stock_t2"),
        3 => Some("base:exchange_stock_t3"),
        4 => Some("base:exchange_stock_t4"),
        _ => None,
    }
}

/// 兑换所得的去向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// 直接送入联网存储。
    NetworkStorage,
    /// 交到玩家手上（背包）。
    Player,
}

/// 兑换机接入联网存储时直接送入存储，否则交给玩家。
pub fn destination(connected_to_network: bool) -> Destination {
    if connected_to_network {
        Destination::NetworkStorage
    } else {
        Destination::Player
    }
}
