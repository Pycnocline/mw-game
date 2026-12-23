//! 铭刻附魔权威命令 `EnchantCmd` 类型定义与 `mw-actions` 转换。
//!
//! 客户端不提交 `world_seed`；服务端统一使用自身权威 `world_seed` 与环境共鸣阵扫描结果。

use mw_actions::enchant::EnchantOp;

/// `AuthorityCommand::Enchant` 的命令标签字节。
pub(super) const TAG: u8 = 29;

/// 铭刻附魔操作载荷（服务端权威执行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnchantCmd {
    /// 铭刻台铭刻（装备或 `blank_scroll` -> `inscribed_scroll`）。
    Inscribe {
        /// 铭刻台方块坐标。
        table_pos: [i32; 3],
        /// 主背包槽位。
        slot: u16,
        /// 候选路线下标（0 稳健、1 专精、2 禁忌冒险）。
        route_index: u8,
    },
    /// 铭刻台手动重调候选池（`10 xp + quartz × 1`）。
    Retune {
        /// 铭刻台方块坐标。
        table_pos: [i32; 3],
    },
    /// 重铸融合台转移/合并词条。
    Transfer {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 目标装备槽位。
        dst_slot: u16,
        /// 源卷轴或源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 重铸融合台同级升阶（`L + L -> L + 1`）。
    Upgrade {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 目标装备槽位。
        dst_slot: u16,
        /// 源卷轴或源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 重铸融合台印模拓印（`imprints_used < 2`）。
    Imprint {
        /// 融合台方块坐标。
        forge_pos: [i32; 3],
        /// 源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 祛魔解刻台净洗常规词条或净化禁忌刻痕。
    Cleanse {
        /// 祛魔台方块坐标。
        basin_pos: [i32; 3],
        /// 装备槽位。
        slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
    /// 祛魔解刻台抽印成卷。
    Extract {
        /// 祛魔台方块坐标。
        basin_pos: [i32; 3],
        /// 源装备槽位。
        src_slot: u16,
        /// 词条稳定 ID。
        entry_id: String,
    },
}

impl EnchantCmd {
    /// 返回目标附魔设施方块坐标。
    pub fn station_pos(&self) -> [i32; 3] {
        match *self {
            Self::Inscribe { table_pos, .. } | Self::Retune { table_pos } => table_pos,
            Self::Transfer { forge_pos, .. }
            | Self::Upgrade { forge_pos, .. }
            | Self::Imprint { forge_pos, .. } => forge_pos,
            Self::Cleanse { basin_pos, .. } | Self::Extract { basin_pos, .. } => basin_pos,
        }
    }

    /// 用服务端权威 `world_seed` 转换为共用编排操作。
    pub fn into_op(&self, world_seed: u64) -> EnchantOp {
        match self {
            Self::Inscribe {
                table_pos,
                slot,
                route_index,
            } => EnchantOp::Inscribe {
                table_pos: *table_pos,
                slot: *slot,
                route_index: *route_index,
                world_seed,
            },
            Self::Retune { table_pos } => EnchantOp::Retune {
                table_pos: *table_pos,
            },
            Self::Transfer {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => EnchantOp::Transfer {
                forge_pos: *forge_pos,
                dst_slot: *dst_slot,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Upgrade {
                forge_pos,
                dst_slot,
                src_slot,
                entry_id,
            } => EnchantOp::Upgrade {
                forge_pos: *forge_pos,
                dst_slot: *dst_slot,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Imprint {
                forge_pos,
                src_slot,
                entry_id,
            } => EnchantOp::Imprint {
                forge_pos: *forge_pos,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
            Self::Cleanse {
                basin_pos,
                slot,
                entry_id,
            } => EnchantOp::Cleanse {
                basin_pos: *basin_pos,
                slot: *slot,
                entry_id: entry_id.clone(),
            },
            Self::Extract {
                basin_pos,
                src_slot,
                entry_id,
            } => EnchantOp::Extract {
                basin_pos: *basin_pos,
                src_slot: *src_slot,
                entry_id: entry_id.clone(),
            },
        }
    }
}
