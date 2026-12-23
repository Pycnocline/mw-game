//! 方块与物品的名字对应、破坏掉落表。
//!
//! 默认按名字对应：物品 `stone` 对应方块 `base:stone`；名字不同或只掉落不放置的写在
//! [`RENAMED`]。数据抄自单机客户端的生存规则，这里只认稳定名称，不使用数值编号，
//! 因此服务端、单机和测试共用同一份。状态族变体（贴墙火把等）的归并依赖方块编号，
//! 由持有注册表的宿主处理，不在本模块。

use mw_items::ItemRegistry;
use mw_world::BlockRegistry;

/// `(方块名, 物品名, 能否反向放置)`：名字不同或只掉落不放置的对应。
pub const RENAMED: [(&str, &str, bool); 32] = [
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
    ("base:specialty_red_crystal", "red_crystal"),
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

/// 生存模式破坏时不产出任何掉落的方块（优先于同名物品回退，保留物品查找与放置能力）。
pub const NO_DROP_BLOCKS: [&str; 1] = [mw_world::SNOW_LAYER];

/// 方块破坏时的掉落来源分类。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropRule {
    /// 明确配置为无掉落，或物品表里不存在对应产物。
    None,
    /// 按默认方块-物品映射掉落。
    Default(String),
    /// 按 [`DROP_OVERRIDES`] 指定的产物掉落。
    Override(String),
    /// 需指定特殊工具才能回收的产物（供剪刀等特殊工具规则使用）。
    SpecialTool {
        /// 回收所需工具类别。
        tool: mw_world::ToolKind,
        /// 回收得到的物品名。
        item: String,
    },
}

/// 判断方块是否明确配置为破坏无掉落。
pub fn is_no_drop(block: &str) -> bool {
    NO_DROP_BLOCKS.contains(&block)
}

/// 能藏着野生麦种的草。
const SEED_GRASS: [&str; 2] = ["base:grass_tuft", "base:tall_grass"];

/// 草里另外藏着的其他作物种子。
const WILD_SEEDS: [&str; 12] = [
    "seed_rye",
    "seed_rice",
    "seed_maize",
    "seed_carrot",
    "seed_cabbage",
    "seed_potato",
    "seed_bean",
    "seed_pumpkin",
    "seed_tomato",
    "seed_chili",
    "seed_melon",
    "seed_berry",
];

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
/// 约八分之一的草丛藏着一粒种子，是农耕的第一份种子来源：一半是小麦，另一半在
/// 其他露天作物里按坐标挑一种。由坐标决定，
/// 单机与服务端一致，重放不变；草本身放不回去，刷不出第二粒。
/// 树叶约十六分之一掉对应树苗。
/// 没装农耕包时物品表里没有种子和树苗，返回 `None`。
pub fn bonus_drop(items: &ItemRegistry, block: &str, pos: [i32; 3]) -> Option<&'static str> {
    if is_no_drop(block) {
        return None;
    }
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
    if (mixed >> 32) & mask != 0 {
        return None;
    }
    // 掉不掉由上面几位决定，掉哪种取更高的位。
    if item == SEED && (mixed >> 48) & 1 == 1 {
        let wild = WILD_SEEDS[(mixed >> 49) as usize % WILD_SEEDS.len()];
        return Some(if items.id(wild).is_some() { wild } else { item });
    }
    Some(item)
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

/// 需主手剪刀才能完整回收的原植物（与普通清理掉落互斥）。
pub const SHEARS_HARVEST: [&str; 10] = [
    "base:leaves",
    "base:leaves_violet",
    "base:leaves_rain",
    "base:leaves_birch",
    "base:leaves_golden",
    "base:leaves_pine",
    "base:leaves_redwood",
    "base:leaves_steam",
    "base:grass_tuft",
    "base:tall_grass",
];

/// 判断方块是否属于剪刀完整回收的原植物。
pub fn is_shears_harvest(block: &str) -> bool {
    SHEARS_HARVEST.contains(&block)
}

/// 普通清理（非剪刀或失去支撑）时额外保留的常规产物：草丛和高草保留植物纤维。
pub fn clear_drop(items: &ItemRegistry, block: &str) -> Option<&'static str> {
    if is_no_drop(block) {
        return None;
    }
    if SEED_GRASS.contains(&block) {
        items.id("fiber")?;
        return Some("fiber");
    }
    None
}

/// 解析方块破坏时的掉落规则。显式无掉落（[`NO_DROP_BLOCKS`]）优先于剪刀回收、改写与同名回退。
pub fn drop_rule_for_block(items: &ItemRegistry, block: &str) -> DropRule {
    if is_no_drop(block) {
        return DropRule::None;
    }
    if is_shears_harvest(block) {
        return match item_for_block(items, block) {
            Some(item) => DropRule::SpecialTool {
                tool: mw_world::ToolKind::Shears,
                item,
            },
            None => DropRule::None,
        };
    }
    if let Some((_, item)) = DROP_OVERRIDES.iter().find(|(b, _)| *b == block) {
        return match items.id(item) {
            Some(_) => DropRule::Override((*item).to_owned()),
            None => DropRule::None,
        };
    }
    match item_for_block(items, block) {
        Some(item) => DropRule::Default(item),
        None => DropRule::None,
    }
}

/// 生存模式破坏这个方块时掉落的物品名，未单独配置时退回 [`item_for_block`]。
pub fn drop_for_block(items: &ItemRegistry, block: &str) -> Option<String> {
    match drop_rule_for_block(items, block) {
        DropRule::Default(item) | DropRule::Override(item) => Some(item),
        DropRule::None | DropRule::SpecialTool { .. } => None,
    }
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
