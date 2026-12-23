//! 小屋与微型前哨的纯确定性宝箱战利品表。
//!
//! 全部物品键均只引用底座 `mw-sandbox` 既有物品清单；
//! 单机与独立服务端共用同一纯函数 [`hut_chest_loot`]。

use mw_worldgen::hash::{below, hash3_versioned};

/// 河湾高脚渔寮主宝箱标签。
pub const CHEST_FISHERY_MAIN: u16 = 0x10;
/// 河湾高脚渔寮栈脚沉箱标签（低概率 `clay` / `copper_ingot`）。
pub const CHEST_FISHERY_SUNKEN: u16 = 0x11;
/// 悬崖采石斜棚矿箱标签。
pub const CHEST_QUARRY_ORE: u16 = 0x20;
/// 巨冠林间哨棚补给箱标签。
pub const CHEST_CANOPY_SUPPLY: u16 = 0x30;
/// 冻原半地穴穹顶窖屋储粮箱标签。
pub const CHEST_TUNDRA_LARDER: u16 = 0x40;
/// 赤砂风塔蓄水舍水具箱标签。
pub const CHEST_WINDCATCHER_WATER: u16 = 0x50;
/// 废旧炭窑与冶炼营燃料矿箱标签。
pub const CHEST_KILN_FUEL: u16 = 0x60;

/// 战利品散列盐值。
const LOOT_SALT: u32 = 0x484C_0000;

/// 单个确定性宝箱战利品条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LootEntry {
    /// 底座 `mw-sandbox` 物品键（不带 `base:` 前缀）。
    pub item: &'static str,
    /// 堆叠数量。
    pub count: u8,
}

impl LootEntry {
    const fn new(item: &'static str, count: u8) -> Self {
        Self { item, count }
    }
}

fn pick_range(seed: i64, version: u32, site_id: u64, tag: u16, slot: u32, min: u8, max: u8) -> u8 {
    let span = u64::from(max.saturating_sub(min)) + 1;
    let h = hash3_versioned(
        version,
        seed,
        LOOT_SALT + slot + u32::from(tag) * 17,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    min + below(h, span) as u8
}

fn pick_one(
    seed: i64,
    version: u32,
    site_id: u64,
    tag: u16,
    slot: u32,
    pool: &[&'static str],
) -> &'static str {
    let h = hash3_versioned(
        version,
        seed,
        LOOT_SALT + 0x100 + slot + u32::from(tag) * 31,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    pool[below(h, pool.len() as u64) as usize]
}

/// 纯确定性计算小屋宝箱内容；相同 `(seed, version, site_id, chest_tag)` 结果恒等。
pub fn hut_chest_loot(seed: i64, version: u32, site_id: u64, chest_tag: u16) -> Vec<LootEntry> {
    let qty =
        |slot: u32, lo: u8, hi: u8| pick_range(seed, version, site_id, chest_tag, slot, lo, hi);
    let pick =
        |slot: u32, pool: &[&'static str]| pick_one(seed, version, site_id, chest_tag, slot, pool);
    match chest_tag {
        CHEST_FISHERY_MAIN => vec![
            LootEntry::new("fishing_rod", 1),
            LootEntry::new("raw_fish", qty(1, 2, 5)),
            LootEntry::new("plank", qty(2, 4, 10)),
            LootEntry::new("fiber", qty(3, 3, 7)),
            LootEntry::new(
                pick(4, &["cooked_fish", "torch", "hatch_wood"]),
                qty(5, 1, 3),
            ),
        ],
        CHEST_FISHERY_SUNKEN => vec![
            LootEntry::new("clay", qty(1, 3, 8)),
            LootEntry::new("copper_ingot", qty(2, 1, 3)),
            LootEntry::new("log", qty(3, 2, 5)),
        ],
        CHEST_QUARRY_ORE => vec![
            LootEntry::new("cobble", qty(1, 8, 16)),
            LootEntry::new("coal", qty(2, 3, 8)),
            LootEntry::new(
                pick(3, &["copper_ore", "iron_ore", "tin_ore"]),
                qty(4, 2, 5),
            ),
            LootEntry::new("torch", qty(5, 3, 8)),
            LootEntry::new(
                pick(6, &["wooden_pick", "copper_pick", "stick"]),
                qty(7, 1, 2),
            ),
        ],
        CHEST_CANOPY_SUPPLY => vec![
            LootEntry::new("ladder_wood", qty(1, 2, 5)),
            LootEntry::new("lantern", 1),
            LootEntry::new("berry", qty(2, 3, 7)),
            LootEntry::new("plank", qty(3, 4, 8)),
            LootEntry::new(pick(4, &["cooked_fish", "fiber", "torch"]), qty(5, 2, 4)),
        ],
        CHEST_TUNDRA_LARDER => vec![
            LootEntry::new("specialty_frost_moss", qty(1, 1, 3)),
            LootEntry::new(
                pick(2, &["roast_meat", "cooked_fish", "berry"]),
                qty(3, 2, 5),
            ),
            LootEntry::new("charcoal", qty(4, 3, 7)),
            LootEntry::new("torch", qty(5, 2, 6)),
            LootEntry::new(pick(6, &["wooden_door", "log_pine", "coal"]), qty(7, 1, 3)),
        ],
        CHEST_WINDCATCHER_WATER => vec![
            LootEntry::new("bucket", 1),
            LootEntry::new("glass", qty(1, 2, 6)),
            LootEntry::new("sandstone", qty(2, 6, 12)),
            LootEntry::new("torch", qty(3, 2, 6)),
            LootEntry::new(pick(4, &["bucket_water", "cloth_orange", "cloth_white"]), 1),
        ],
        CHEST_KILN_FUEL => vec![
            LootEntry::new("charcoal", qty(1, 4, 9)),
            LootEntry::new("coal", qty(2, 2, 6)),
            LootEntry::new("log", qty(3, 4, 8)),
            LootEntry::new(pick(4, &["copper_ore", "iron_ore"]), qty(5, 2, 4)),
            LootEntry::new(
                pick(6, &["copper_ingot", "iron_ingot", "torch"]),
                qty(7, 1, 2),
            ),
        ],
        _ => vec![
            LootEntry::new("plank", qty(1, 3, 6)),
            LootEntry::new("stick", qty(2, 4, 8)),
            LootEntry::new("torch", qty(3, 2, 4)),
            LootEntry::new("berry", qty(4, 1, 3)),
        ],
    }
}
