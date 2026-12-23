//! 纯整数历练发放公式、触媒映射与防重复刷点追踪器（单机与服务端共用）。

use mw_enchant::Lineage;
use mw_items::ItemRegistry;
use std::collections::{BTreeMap, BTreeSet};

/// 铭刻附魔的三类底座设施。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnchantStation {
    /// 铭刻台。
    InscriptionTable,
    /// 重铸融合台。
    FusionForge,
    /// 祛魔解刻台。
    DisenchantBasin,
}

/// 设施对应的世界方块稳定名称。
pub const fn station_block(kind: EnchantStation) -> &'static str {
    match kind {
        EnchantStation::InscriptionTable => mw_sandbox::enchant::INSCRIPTION_TABLE,
        EnchantStation::FusionForge => mw_sandbox::enchant::FUSION_FORGE,
        EnchantStation::DisenchantBasin => mw_sandbox::enchant::DISENCHANT_BASIN,
    }
}

/// 谱系铭刻消耗的基础材料物品键（均为 `basics.json` 内的普通堆叠材料）。
pub const fn catalyst_item(lineage: Lineage) -> &'static str {
    match lineage {
        Lineage::Archive => "fiber",
        Lineage::Crystal => "quartz",
        Lineage::Hearth => "coal",
        Lineage::Sylvan => "fiber",
        Lineage::Signal => "copper_ingot",
        Lineage::Abyssal => "quartz",
    }
}

/// 判定世界方块名是否为矿石方块（剥离 `base:` 前缀与状态变体）。
pub fn is_ore_block(raw_block_name: &str) -> bool {
    let base = mw_enchant::normalize_block_base(raw_block_name);
    base.starts_with("ore_")
}

/// 计算采掘天然矿石的历练点数。
///
/// 玩家放置过的矿石方块（`player_placed == true`）一律返回 `0`，防止原地反复放挖刷历练。
/// 配方按 `max(0, hardness / 10)` 取整，其中 `hardness = hardness_ms / 100`。
pub fn mining_xp(hardness_ms: u32, raw_block_name: &str, player_placed: bool) -> u64 {
    if player_placed || !is_ore_block(raw_block_name) {
        return 0;
    }
    let hardness = hardness_ms / 100;
    u64::from(hardness / 10)
}

/// 计算从熔炉输出槽取出成品获得的历练点数（每件 `1..=3` 点，按物品档位纯函数推导）。
///
/// 按件线性累加，避免单件分次取物与整叠取物收益不一致。
pub fn furnace_pickup_xp(item_key: &str, count: u32) -> u64 {
    if count == 0 {
        return 0;
    }
    let base = item_key.strip_prefix("base:").unwrap_or(item_key);
    let per_item: u64 = match base {
        "tungsten_ingot" | "titanium_ingot" | "steel_ingot" | "bronze_ingot" | "brass_ingot" => 3,
        "iron_ingot" | "gold_ingot" | "nickel_ingot" | "silicon_ingot" | "glass" | "quartz" => 2,
        _ => 1,
    };
    per_item.saturating_mul(u64::from(count))
}

/// 计算首次合成核心工具、护甲或设施的一次性里程碑历练点数。
pub fn first_craft_xp(item_key: &str, reg: &ItemRegistry) -> u64 {
    let base = item_key.strip_prefix("base:").unwrap_or(item_key);
    if matches!(
        base,
        "inscription_table"
            | "fusion_forge"
            | "disenchant_basin"
            | "archive_shelf"
            | "furnace"
            | "workbench"
            | "crafter"
            | "casting_bed"
    ) {
        return 15;
    }
    let Some(id) = reg.id(base) else {
        return 0;
    };
    let def = reg.get(id);
    if let Some(tool) = def.tool {
        return match tool.tier {
            0 | 1 => 5,
            2 => 8,
            _ => 12,
        };
    }
    if let Some(armor) = def.armor {
        return match armor.defense {
            0..=2 => 6,
            3..=4 => 10,
            _ => 14,
        };
    }
    0
}

/// 计算击败敌怪的历练点数（普通 `8` 点，精英 `25` 点）。
pub const fn mob_kill_xp(is_elite: bool) -> u64 {
    if is_elite {
        25
    } else {
        8
    }
}

/// 宿主共用的历练防刷追踪器：记录玩家放置的矿石坐标与已领取的首次合成里程碑。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XpTracker {
    placed_ores: BTreeSet<[i32; 3]>,
    crafted: BTreeMap<u64, BTreeSet<String>>,
}

impl XpTracker {
    /// 记录玩家放置了矿石方块；非矿石忽略。
    pub fn mark_placed(&mut self, pos: [i32; 3], raw_block_name: &str) {
        if is_ore_block(raw_block_name) {
            self.placed_ores.insert(pos);
        }
    }

    /// 方块被挖掉时查询并清除玩家放置标记，返回本次应发放的采掘历练。
    pub fn settle_break(&mut self, pos: [i32; 3], hardness_ms: u32, raw_block_name: &str) -> u64 {
        let was_placed = self.placed_ores.remove(&pos);
        mining_xp(hardness_ms, raw_block_name, was_placed)
    }

    /// 查询某位置当前是否登记为玩家放置矿石。
    pub fn is_player_placed(&self, pos: [i32; 3]) -> bool {
        self.placed_ores.contains(&pos)
    }

    /// 首次合成里程碑判定：若该玩家尚未领过 `item_key`，登记并返回奖励点数，否则返回 `0`。
    pub fn claim_first_craft(&mut self, player: u64, item_key: &str, reg: &ItemRegistry) -> u64 {
        let xp = first_craft_xp(item_key, reg);
        if xp == 0 {
            return 0;
        }
        let base = item_key.strip_prefix("base:").unwrap_or(item_key);
        let seen = self.crafted.entry(player).or_default();
        if seen.insert(base.to_owned()) {
            xp
        } else {
            0
        }
    }
}
