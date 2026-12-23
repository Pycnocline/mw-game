//! 铭刻附魔原子事务与历练发放规则，供单机与服务端共用。
//!
//! 全部校验与扣料经 `mw-enchant` 与 `mw-mod-player` 的 `PlayerStage` 原子执行：
//! 任一步骤失败则整笔拒绝，零扣料、零历练损失，且绝不静默丢弃携带 `ItemData` 的物品堆。

mod tx;
mod tx_disenchant;
mod tx_fuse;
mod tx_inscribe;
mod xp;

pub use mw_enchant::{ResonanceSummary, RouteOffer};
pub use tx::{preview_at, run_enchant, scan_table_resonance, EnchantOp, EnchantOutcome};
pub use xp::{
    catalyst_item, first_craft_xp, furnace_pickup_xp, is_ore_block, mining_xp, mob_kill_xp,
    station_block, EnchantStation, XpTracker,
};
