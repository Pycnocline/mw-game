//! 方块与物品的名字对应、破坏掉落表。
//!
//! 默认按名字对应：物品 `stone` 对应方块 `base:stone`；名字不同或只掉落不放置的写在
//! [`RENAMED`]。数据抄自单机客户端的生存规则，这里只认稳定名称，不使用数值编号，
//! 因此服务端、单机和测试共用同一份。状态族变体（贴墙火把等）的归并依赖方块编号，
//! 由持有注册表的宿主处理，不在本模块。

use mw_items::ItemRegistry;
use mw_world::BlockRegistry;

/// `(方块名, 物品名, 能否反向放置)`：名字不同或只掉落不放置的对应。
pub const RENAMED: [(&str, &str, bool); 34] = [
    ("base:lantern_hanging", "lantern", false),
    // 树苗只能经农耕包种在泥土或草地上，不能当普通方块放。
    ("base:sapling_oak", "sapling_oak", false),
    ("base:sapling_birch", "sapling_birch", false),
    ("base:sapling_pine", "sapling_pine", false),
    ("base:sapling_steam", "sapling_steam", false),
    ("base:planks", "plank", true),
    // 物品管和流体管一档在方块表里叫 t0，物品沿用旧名。
    ("base:pipe_t0", "pipe", true),
    ("base:fluid_pipe_t0", "fluid_pipe", true),
    ("base:ore_iron", "iron_ore", true),
    ("base:ore_copper", "copper_ore", true),
    ("base:ore_coal", "coal", false),
    ("base:ore_tin", "tin_ore", false),
    ("base:ore_zinc", "zinc_ore", false),
    ("base:ore_nickel", "nickel_ore", false),
    ("base:ore_quartz", "quartz", false),
    // 挖花草得到的东西：灌木出浆果，草类出植物纤维。没有对应物品的花和蘑菇暂时没有掉落。
    ("base:torch_floor", "torch", true),
    // 变了火色的篝火拆下来还是篝火。
    ("base:campfire_copper", "campfire", false),
    ("base:campfire_tin", "campfire", false),
    ("base:campfire_zinc", "campfire", false),
    ("base:campfire_iron", "campfire", false),
    ("base:campfire_nickel", "campfire", false),
    ("base:shrub", "berry", false),
    ("base:grass_tuft", "fiber", false),
    ("base:tall_grass", "fiber", false),
    ("base:fern", "fiber", false),
    ("base:dry_tuft", "fiber", false),
    ("base:snow_tuft", "fiber", false),
    ("base:reed", "fiber", false),
    ("base:cattail", "fiber", false),
    ("base:wooden_door_lower_closed", "wooden_door", true),
    ("base:wooden_door_upper_closed", "wooden_door", false),
    ("base:wooden_door_lower_open", "wooden_door", false),
    ("base:wooden_door_upper_open", "wooden_door", false),
    // 床头拆了掉整张床；放置只能放床尾。
    ("base:bed_head", "bed", false),
];

/// `(方块名, 掉落物品名)`：生存模式破坏时不掉自身对应物品的方块。
///
/// 各地貌带的地表只是换了外观的泥土，挖下来都归成泥土：走几个地方就攒十来种只差颜色的土，
/// 一种占一格，背包很快就满。
pub const DROP_OVERRIDES: [(&str, &str); 16] = [
    ("base:stone", "cobble"),
    ("base:specialty_red_crystal", "item_red_crystal"),
    ("base:biome_surface_lavender", "dirt"),
    ("base:biome_surface_blossom", "dirt"),
    ("base:biome_surface_redwood", "dirt"),
    ("base:biome_surface_rain", "dirt"),
    ("base:biome_surface_grove", "dirt"),
    ("base:biome_surface_birch", "dirt"),
    ("base:biome_surface_golden", "dirt"),
    ("base:biome_surface_highland", "dirt"),
    ("base:biome_surface_riverbank", "dirt"),
    ("base:biome_surface_wetland", "dirt"),
    ("base:biome_surface_dry_steppe", "dirt"),
    ("base:biome_surface_boreal", "dirt"),
    ("base:biome_surface_snow_ridge", "dirt"),
    ("base:biome_surface_gravel_flat", "gravel"),
];

/// 能藏着野生麦种的草。
const SEED_GRASS: [&str; 2] = ["base:grass_tuft", "base:tall_grass"];

/// `(树叶, 能掉的树苗)`。
const LEAF_SAPLINGS: [(&str, &str); 8] = [
    ("base:leaves", "sapling_oak"),
    ("base:leaves_violet", "sapling_oak"),
    ("base:leaves_rain", "sapling_oak"),
    ("base:leaves_birch", "sapling_birch"),
    ("base:leaves_golden", "sapling_birch"),
    ("base:leaves_pine", "sapling_pine"),
    ("base:leaves_redwood", "sapling_pine"),
    ("base:leaves_steam", "sapling_steam"),
];

/// 拆 `pos` 处的方块时在固定掉落之外再给的物品名。
///
/// 约八分之一的草丛藏着一粒小麦种子，是农耕的第一份种子来源。由坐标决定，
/// 单机与服务端一致，重放不变；草本身放不回去，刷不出第二粒。
/// 树叶约十六分之一掉对应树苗。
/// 没装农耕包时物品表里没有种子和树苗，返回 `None`。
pub fn bonus_drop(items: &ItemRegistry, block: &str, pos: [i32; 3]) -> Option<&'static str> {
    const SEED: &str = "seed_wheat";
    let (item, mask) = if SEED_GRASS.contains(&block) {
        (SEED, 7)
    } else {
        let leaf = LEAF_SAPLINGS.iter().find(|(l, _)| *l == block)?;
        (leaf.1, 15)
    };
    items.id(item)?;
    let mixed = pos.iter().fold(0x9e37_79b9_7f4a_7c15_u64, |h, &v| {
        (h ^ u64::from(v as u32)).wrapping_mul(0xbf58_476d_1ce4_e5b9)
    });
    ((mixed >> 32) & mask == 0).then_some(item)
}

/// 拆掉这个方块对应的物品名（显示名、取块用）。
///
/// 先查 [`RENAMED`]，否则取 `base:` 后的名字（去掉 `_ready`、`_lit` 发光后缀）作为物品名；物品表里没有该物品则返回 `None`。
pub fn item_for_block(items: &ItemRegistry, block: &str) -> Option<String> {
    let name = RENAMED
        .iter()
        .find(|(b, _, _)| *b == block)
        .map(|(_, item, _)| *item)
        .or_else(|| block.strip_prefix("base:"))?;
    // 状态变体（`:top`、`:east` 之类）拆下来是本名的物品。
    let name = name.split_once(':').map_or(name, |(base, _)| base);
    if items.id(name).is_some() {
        return Some(name.to_owned());
    }
    // 设备部件的发光变体、门类的“开”状态拆下来是本名的物品。
    let base = mw_world::glow::base_name(name);
    let base = base
        .strip_suffix("_open")
        .filter(|b| items.id(b).is_some())
        .unwrap_or(base);
    if items.id(base).is_some() {
        return Some(base.to_owned());
    }
    signal_item(name)
        .filter(|b| items.id(b).is_some())
        .map(str::to_owned)
}

/// 信号元件换了设置也还是同一种物品。
const SIGNAL_MODES: [(&str, &str); 5] = [
    ("signal_delay_2", "signal_delay"),
    ("signal_delay_4", "signal_delay"),
    ("signal_delay_8", "signal_delay"),
    ("signal_gate_xor", "signal_gate"),
    ("signal_compare_subtract", "signal_compare"),
];

/// 去掉信号电路方块名里的朝向、外观和设置，得到物品名。
fn signal_item(name: &str) -> Option<&str> {
    let name = name.split(':').next()?;
    let name = name
        .strip_suffix("_on")
        .or_else(|| name.strip_suffix("_busy"))
        .unwrap_or(name);
    let mode = SIGNAL_MODES.iter().find(|(mode, _)| *mode == name);
    Some(mode.map_or(name, |(_, item)| item))
}

/// 生存模式破坏这个方块时掉落的物品名，未单独配置时退回 [`item_for_block`]。
pub fn drop_for_block(items: &ItemRegistry, block: &str) -> Option<String> {
    DROP_OVERRIDES
        .iter()
        .find(|(b, _)| *b == block)
        .and_then(|(_, item)| items.id(item).map(|_| (*item).to_owned()))
        .or_else(|| item_for_block(items, block))
}

/// 手持这个物品（按物品名）能放下的方块名；方块表里没有对应方块则返回 `None`。
///
/// `RENAMED` 里标记为不可放置的行不参与反向查找。
pub fn block_for_item(blocks: &dyn BlockRegistry, item: &str) -> Option<String> {
    let renamed = RENAMED
        .iter()
        .find(|(_, i, place)| *place && *i == item)
        .map(|(b, _, _)| (*b).to_owned());
    let own = format!("base:{item}");
    if RENAMED
        .iter()
        .any(|(b, i, place)| !place && *i == item && *b == own)
    {
        return None;
    }
    let name = renamed.unwrap_or_else(|| format!("base:{item}"));
    blocks.lookup(&name).map(|_| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_surface_drops_plain_soil() {
        let (items, _) = crate::builtin().unwrap();
        for i in items.ids() {
            let key = &items.get(i).key;
            if key.starts_with("biome_surface_") {
                let drop = drop_for_block(&items, &format!("base:{key}"));
                assert!(matches!(drop.as_deref(), Some("dirt" | "gravel")), "{key}");
            }
        }
    }

    #[test]
    fn table_is_unambiguous() {
        // 同一个物品至多一行可放置，否则反向查找不唯一。
        for (i, (_, item, place)) in RENAMED.iter().enumerate() {
            if *place {
                assert!(RENAMED[i + 1..].iter().all(|(_, o, p)| !(*p && o == item)));
            }
        }
    }

    #[test]
    fn items_resolve_through_builtin_registry() {
        let (items, _) = crate::builtin().unwrap();
        assert_eq!(item_for_block(&items, "base:no_such_block"), None);
        assert_eq!(drop_for_block(&items, "base:no_such_block"), None);
        assert_eq!(
            item_for_block(&items, "base:planks").as_deref(),
            Some("plank")
        );
        assert_eq!(
            item_for_block(&items, "base:stone").as_deref(),
            Some("stone")
        );
        assert_eq!(
            drop_for_block(&items, "base:stone").as_deref(),
            Some("cobble")
        );
        assert_eq!(
            drop_for_block(&items, "base:ore_coal").as_deref(),
            Some("coal")
        );
        assert_eq!(
            drop_for_block(&items, "base:ore_sulfur").as_deref(),
            Some("ore_sulfur")
        );
        assert_eq!(
            drop_for_block(&items, "base:reed").as_deref(),
            Some("fiber")
        );
    }

    #[test]
    fn leaves_sometimes_drop_their_sapling_and_saplings_are_not_placeable() {
        let mut catalog = mw_items::Catalog::default();
        crate::append_items(&mut catalog).unwrap();
        let farm = r#"{"items":[{"key":"sapling_oak","name":"s","category":"material","max_stack":64,"color":1}]}"#;
        catalog.append(farm, r#"{"recipes":[]}"#).unwrap();
        let items = catalog.build().unwrap().0;
        let hits = (0..1600)
            .filter(|&x| bonus_drop(&items, "base:leaves", [x, 70, 3]).is_some())
            .count();
        assert!((60..140).contains(&hits), "约十六分之一，实际 {hits}");
        let mut blocks = mw_world::Registry::new();
        blocks
            .register(mw_world::BlockDef::solid("base:sapling_oak", 0))
            .unwrap();
        assert_eq!(block_for_item(&blocks, "sapling_oak"), None);
    }

    #[test]
    fn a_fraction_of_grass_hides_the_first_seed() {
        let mut catalog = mw_items::Catalog::default();
        crate::append_items(&mut catalog).unwrap();
        let farm = r#"{"items":[{"key":"seed_wheat","name":"s","category":"material","max_stack":64,"color":1}]}"#;
        catalog.append(farm, r#"{"recipes":[]}"#).unwrap();
        let items = catalog.build().unwrap().0;
        let count = |block| {
            (0..1000)
                .filter(|&x| bonus_drop(&items, block, [x, 70, 3]).is_some())
                .count()
        };
        // 期望值按八分之一手推：一千格约 125 格，给统计波动留余量。
        assert!((90..160).contains(&count("base:grass_tuft")));
        assert_eq!(count("base:stone"), 0);
        let bare = crate::builtin().unwrap().0;
        assert_eq!(bonus_drop(&bare, "base:grass_tuft", [0, 0, 0]), None);
    }
}
