//! 铭刻附魔原子事务入口：共鸣扫描、候选池预览与各事务分派。

use super::xp::{station_block, EnchantStation};
use super::{tx_disenchant, tx_fuse, tx_inscribe};
use mw_enchant::{
    encode_ench, EnchantData, EnchantError, ResonanceSummary, RouteOffer, ENCH_DATA_KEY,
};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_player::{Op, Plan, PlayerDomain, PlayerStage, PlayersState};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::{Domain, Reject, ResKey};

pub use super::tx_inscribe::{preview_at, scan_table_resonance};

/// 铭刻附魔原子事务操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnchantOp {
    /// 铭刻台按路线序号对主背包 `slot` 的装备或 `blank_scroll` 执行铭刻。
    Inscribe {
        /// 铭刻台方块坐标。
        table_pos: [i32; 3],
        /// 主背包槽位号。
        slot: u16,
        /// 候选路线下标（0 稳健、1 专精、2 禁忌冒险）。
        route_index: u8,
        /// 世界种子。
        world_seed: u64,
    },
    /// 铭刻台手动重调候选池（`10 xp + quartz × 1`，推进 `ench_nonce += 1`）。
    Retune {
        /// 铭刻台方块坐标。
        table_pos: [i32; 3],
    },
    /// 重铸融合台：从 `src_slot`（卷轴或源装备）转移/合并 `entry_id` 至 `dst_slot`。
    Transfer {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 目标装备主背包槽位。
        dst_slot: u16,
        /// 源卷轴或源装备主背包槽位。
        src_slot: u16,
        /// 要转移的词条 ID。
        entry_id: String,
    },
    /// 重铸融合台：同级升阶（`L + L -> L + 1`）。
    Upgrade {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 目标装备主背包槽位。
        dst_slot: u16,
        /// 源卷轴或源装备主背包槽位。
        src_slot: u16,
        /// 要升阶的词条 ID。
        entry_id: String,
    },
    /// 重铸融合台：印模拓印（`imprints_used < 2`，产出 `imprints_used = 2` 的单条铭文卷轴）。
    Imprint {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 源装备主背包槽位。
        src_slot: u16,
        /// 要拓印的词条 ID。
        entry_id: String,
    },
    /// 祛魔解刻台：净洗常规词条（返还 `500‰` 历练）或净化禁忌刻痕（收取 `15 xp`）。
    Cleanse {
        /// 祛魔台方块坐标。
        basin_pos: [i32; 3],
        /// 装备主背包槽位。
        slot: u16,
        /// 要移除的词条 ID。
        entry_id: String,
    },
    /// 祛魔解刻台：抽印词条为单条铭文卷轴（继承源装备 `imprints_used`）。
    Extract {
        /// 祛魔台方块坐标。
        basin_pos: [i32; 3],
        /// 源装备主背包槽位。
        src_slot: u16,
        /// 要抽印的词条 ID。
        entry_id: String,
    },
}

/// 原子事务核对通过后的输出结果（暂存差量需由宿主提交）。
#[derive(Clone, Debug, PartialEq)]
pub struct EnchantOutcome {
    /// 待提交的玩家域差量。
    pub stage: PlayerStage,
    /// 本次交易后的历练净变动（负值为扣除，正值为返还）。
    pub xp_delta: i64,
    /// 本次交易后的 `ench_nonce`。
    pub ench_nonce: u64,
    /// 本次写入目标装备或产出卷轴的 `ench.v1` 规范字节（无写入或已清空为 `None`）。
    pub resulting_ench: Option<Vec<u8>>,
    /// 铭刻操作时的三路线预览快照。
    pub preview: Option<Vec<RouteOffer>>,
    /// 铭刻操作时的环境共鸣阵扫描结果。
    pub resonance: Option<ResonanceSummary>,
}

pub(super) fn map_ench_err(err: EnchantError) -> Reject {
    match err {
        EnchantError::MutexConflict { .. } => Reject::Conflict,
        EnchantError::ImprintLimitReached => Reject::Invalid("该装备已达拓印上限（2/2）"),
        EnchantError::CapacityRollback { .. } => {
            Reject::Invalid("当前占用容量超过基础容量，无法净化易散铭印")
        }
        EnchantError::CapacityExceeded { .. } => Reject::Invalid("词条容量超出上限"),
        EnchantError::EntryLimitExceeded { .. } => Reject::Invalid("词条数量超出上限"),
        EnchantError::IncompatibleTarget { .. } => Reject::Invalid("词条不适用于该装备"),
        EnchantError::CannotUpgrade { .. } => Reject::Invalid("词条无法同级升阶"),
        EnchantError::EntryMissing(_) => Reject::Missing,
        _ => Reject::Invalid("铭刻校验失败"),
    }
}

pub(super) fn require_station(
    terrain: &dyn TerrainRead,
    pos: [i32; 3],
    kind: EnchantStation,
) -> Result<(), Reject> {
    let block = terrain.block(pos).ok_or(Reject::Missing)?;
    let spec = terrain.break_spec(block).ok_or(Reject::Missing)?;
    if spec.name != station_block(kind) {
        return Err(Reject::Invalid("目标方块不是对应附魔设施"));
    }
    Ok(())
}

/// 构造替换或移除 `ench.v1` 后的 `ResKey`，完整保留物品上的其他 `ItemData` 键值。
pub(super) fn replace_ench_key(
    reg: &ItemRegistry,
    stack: ItemStack,
    new_ench: Option<&EnchantData>,
) -> Result<(ResKey, Option<Vec<u8>>), Reject> {
    let old_key = crate::base::keys::res_key(reg, stack);
    let mut data: Vec<(String, Vec<u8>)> = old_key
        .data
        .into_iter()
        .filter(|(k, _)| k != ENCH_DATA_KEY)
        .collect();
    let encoded = match new_ench {
        None => None,
        Some(d) if d.is_empty() => None,
        Some(d) => Some(encode_ench(d).map_err(map_ench_err)?),
    };
    if let Some(bytes) = &encoded {
        data.push((ENCH_DATA_KEY.to_owned(), bytes.clone()));
    }
    data.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((ResKey::new(old_key.item, data), encoded))
}

/// 把一串玩家域操作原子叠加到 `stage`，任一步失败即返回拒绝。
pub(super) fn apply_all(
    players: &PlayersState,
    player: u64,
    ops: Vec<Op>,
) -> Result<PlayerStage, Reject> {
    let mut stage = PlayerStage::default();
    for op in ops {
        PlayerDomain::apply(players, &mut stage, &Plan { player, op })?;
    }
    Ok(stage)
}

/// 在只读玩家表与地形视图上执行一次铭刻附魔原子事务。
///
/// 失败时返回 `Err(Reject)`，调用方状态完全不受影响。
pub fn run_enchant(
    players: &PlayersState,
    player: u64,
    terrain: &dyn TerrainRead,
    op: &EnchantOp,
    expect_rev: Option<u64>,
) -> Result<EnchantOutcome, Reject> {
    let _ = players.core(player).ok_or(Reject::Missing)?;
    let rev = players.rev(player);
    if let Some(expected) = expect_rev.filter(|&e| e != rev) {
        return Err(Reject::Stale {
            scope: mw_mod_player::scope(player),
            expected,
            actual: rev,
        });
    }
    match op {
        EnchantOp::Inscribe {
            table_pos,
            slot,
            route_index,
            world_seed,
        } => tx_inscribe::run_inscribe(
            players,
            player,
            terrain,
            (*table_pos, *slot, *route_index, *world_seed),
        ),
        EnchantOp::Retune { table_pos } => {
            tx_inscribe::run_retune(players, player, terrain, *table_pos)
        }
        EnchantOp::Transfer {
            forge_pos,
            dst_slot,
            src_slot,
            entry_id,
        } => tx_fuse::run_fuse(
            players,
            player,
            terrain,
            (*forge_pos, *dst_slot, *src_slot, entry_id, false),
        ),
        EnchantOp::Upgrade {
            forge_pos,
            dst_slot,
            src_slot,
            entry_id,
        } => tx_fuse::run_fuse(
            players,
            player,
            terrain,
            (*forge_pos, *dst_slot, *src_slot, entry_id, true),
        ),
        EnchantOp::Imprint {
            forge_pos,
            src_slot,
            entry_id,
        } => tx_fuse::run_imprint(players, player, terrain, *forge_pos, *src_slot, entry_id),
        EnchantOp::Cleanse {
            basin_pos,
            slot,
            entry_id,
        } => tx_disenchant::run_cleanse(players, player, terrain, *basin_pos, *slot, entry_id),
        EnchantOp::Extract {
            basin_pos,
            src_slot,
            entry_id,
        } => tx_disenchant::run_extract(players, player, terrain, *basin_pos, *src_slot, entry_id),
    }
}
