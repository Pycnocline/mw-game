//! Tier 1B 高塔与纵深地标的纯确定性宝箱战利品表。
//!
//! 全部物品键仅引用底座 `mw-sandbox` 既有物品清单；
//! 单机与无窗口独立服务端共用同一纯函数 [`tower_chest_loot`]。

use crate::loot_huts::LootEntry;
use mw_worldgen::hash::{below, hash3_versioned};

/// 悬臂烽火信号塔中层补给箱标签。
pub const CHEST_BEACON_SUPPLY: u16 = 0x101;
/// 断旋观星残塔顶层高阶宝箱标签。
pub const CHEST_OBS_ARCHIVE: u16 = 0x102;
/// 跨谷石拱门楼塔桥底悬吊密室箱标签。
pub const CHEST_VIADUCT_HANGING: u16 = 0x103;
/// 玄武岩地热排汽尖塔休息层补给箱标签。
pub const CHEST_GEOTHERMAL_CACHE: u16 = 0x104;
/// 悬链浮空吊塔顶部主宝箱标签。
pub const CHEST_SKYWATCH_TOP_A: u16 = 0x105;
/// 悬链浮空吊塔顶部副宝箱标签。
pub const CHEST_SKYWATCH_TOP_B: u16 = 0x106;

/// 高塔战利品散列盐值。
const TOWER_LOOT_SALT: u32 = 0x5457_0000;

fn pick_range(seed: i64, version: u32, site_id: u64, tag: u16, slot: u32, min: u8, max: u8) -> u8 {
    let span = u64::from(max.saturating_sub(min)) + 1;
    let h = hash3_versioned(
        version,
        seed,
        TOWER_LOOT_SALT + slot + u32::from(tag) * 19,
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
        TOWER_LOOT_SALT + 0x120 + slot + u32::from(tag) * 29,
        (site_id >> 32) as i64,
        i64::from(tag),
        site_id as i64,
    );
    pool[below(h, pool.len() as u64) as usize]
}

/// 纯确定性计算高塔宝箱内容；相同 `(seed, version, site_id, chest_tag)` 结果恒等。
pub fn tower_chest_loot(seed: i64, version: u32, site_id: u64, chest_tag: u16) -> Vec<LootEntry> {
    let qty =
        |slot: u32, lo: u8, hi: u8| pick_range(seed, version, site_id, chest_tag, slot, lo, hi);
    let pick =
        |slot: u32, pool: &[&'static str]| pick_one(seed, version, site_id, chest_tag, slot, pool);
    match chest_tag {
        CHEST_BEACON_SUPPLY => vec![
            LootEntry {
                item: "coal",
                count: qty(1, 5, 12),
            },
            LootEntry {
                item: "lantern",
                count: qty(2, 1, 2),
            },
            LootEntry {
                item: "plank",
                count: qty(3, 6, 14),
            },
            LootEntry {
                item: "ladder_wood",
                count: qty(4, 3, 6),
            },
            LootEntry {
                item: pick(5, &["roast_meat", "cooked_fish", "berry"]),
                count: qty(6, 2, 5),
            },
            LootEntry {
                item: pick(7, &["iron_ingot", "campfire", "torch"]),
                count: qty(8, 1, 4),
            },
        ],
        CHEST_OBS_ARCHIVE => vec![
            LootEntry {
                item: "copper_block",
                count: qty(1, 1, 3),
            },
            LootEntry {
                item: "glass",
                count: qty(2, 4, 10),
            },
            LootEntry {
                item: "quartz",
                count: qty(3, 3, 8),
            },
            LootEntry {
                item: "iron_ingot",
                count: qty(4, 3, 6),
            },
            LootEntry {
                item: pick(5, &["bronze_bell", "lantern", "copper_pick"]),
                count: 1,
            },
        ],
        CHEST_VIADUCT_HANGING => vec![
            LootEntry {
                item: "hatch_wood",
                count: qty(1, 2, 5),
            },
            LootEntry {
                item: "ladder_wood",
                count: qty(2, 4, 8),
            },
            LootEntry {
                item: "iron_ingot",
                count: qty(3, 2, 6),
            },
            LootEntry {
                item: "cobble",
                count: qty(4, 8, 16),
            },
            LootEntry {
                item: pick(5, &["copper_pick", "iron_pick", "bucket"]),
                count: 1,
            },
        ],
        CHEST_GEOTHERMAL_CACHE => vec![
            LootEntry {
                item: "cooled_basalt",
                count: qty(1, 6, 14),
            },
            LootEntry {
                item: "sulfur",
                count: qty(2, 3, 8),
            },
            LootEntry {
                item: "nickel_ore",
                count: qty(3, 2, 5),
            },
            LootEntry {
                item: "bucket_water",
                count: 1,
            },
            LootEntry {
                item: pick(4, &["iron_ingot", "quartz", "charcoal"]),
                count: qty(5, 2, 6),
            },
        ],
        CHEST_SKYWATCH_TOP_A => vec![
            LootEntry {
                item: "iron_block",
                count: qty(1, 1, 2),
            },
            LootEntry {
                item: "quartz",
                count: qty(2, 4, 10),
            },
            LootEntry {
                item: "nickel_ore",
                count: qty(3, 3, 6),
            },
            LootEntry {
                item: pick(4, &["cloth_blue", "cloth_red"]),
                count: qty(5, 2, 6),
            },
            LootEntry {
                item: "iron_pick",
                count: 1,
            },
        ],
        CHEST_SKYWATCH_TOP_B => vec![
            LootEntry {
                item: "copper_ingot",
                count: qty(1, 4, 10),
            },
            LootEntry {
                item: "sulfur",
                count: qty(2, 3, 7),
            },
            LootEntry {
                item: "ladder_wood",
                count: qty(3, 4, 8),
            },
            LootEntry {
                item: pick(4, &["lantern", "coal_block", "glass"]),
                count: qty(5, 2, 4),
            },
        ],
        _ => vec![
            LootEntry {
                item: "cobble",
                count: qty(1, 4, 8),
            },
            LootEntry {
                item: "torch",
                count: qty(2, 3, 6),
            },
            LootEntry {
                item: "iron_ingot",
                count: qty(3, 1, 3),
            },
        ],
    }
}
