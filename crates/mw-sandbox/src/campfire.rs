//! 篝火与火焰认矿：篝火方块的登记、矿与火色的对应，以及“撒一把土看地下有什么”的探查规则。
//!
//! 只读世界、不记状态。什么时候变色、变多久由宿主按游戏时间决定。

use mw_world::{BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Registry, TextureLayout};

/// 平常燃着的篝火，也是物品对应的方块。
pub const CAMPFIRE: &str = "base:campfire";

/// 一种能把火染色的矿。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flame {
    /// 地里的矿石方块。
    pub ore_block: &'static str,
    /// 撒进火里的矿石物品。
    pub ore_item: &'static str,
    /// 变色后的篝火方块。
    pub fire: &'static str,
    /// 火光颜色。
    pub color: [u8; 3],
    /// 提示文字的键：认出手里的矿、探到地下的矿。两句都写明颜色，不只靠看。
    pub notes: [&'static str; 2],
}

/// 火色表。铜绿、锡蓝白、锌青、铁金、镍银白。
pub const FLAMES: [Flame; 5] = [
    Flame {
        ore_block: "base:ore_copper",
        ore_item: "copper_ore",
        fire: "base:campfire_copper",
        color: [0x4a, 0xff, 0x62],
        notes: ["play.campfire.is_copper", "play.campfire.below_copper"],
    },
    Flame {
        ore_block: "base:ore_tin",
        ore_item: "tin_ore",
        fire: "base:campfire_tin",
        color: [0x7a, 0xa8, 0xff],
        notes: ["play.campfire.is_tin", "play.campfire.below_tin"],
    },
    Flame {
        ore_block: "base:ore_zinc",
        ore_item: "zinc_ore",
        fire: "base:campfire_zinc",
        color: [0x3c, 0xf0, 0xe0],
        notes: ["play.campfire.is_zinc", "play.campfire.below_zinc"],
    },
    Flame {
        ore_block: "base:ore_iron",
        ore_item: "iron_ore",
        fire: "base:campfire_iron",
        color: [0xff, 0xd8, 0x3a],
        notes: ["play.campfire.is_iron", "play.campfire.below_iron"],
    },
    Flame {
        ore_block: "base:ore_nickel",
        ore_item: "nickel_ore",
        fire: "base:campfire_nickel",
        color: [0xf0, 0xf4, 0xff],
        notes: ["play.campfire.is_nickel", "play.campfire.below_nickel"],
    },
];

/// 撒进火里能探地下的散土碎石（物品名）。
pub const SOILS: [&str; 6] = ["dirt", "grass", "gravel", "sand", "red_sand", "cobble"];

/// 每种火色烧多久，游戏毫秒。
pub const COLOR_MS: u64 = 5_000;
/// 离篝火超过这么多格就提前变回来，免得区块带着颜色卸载。
pub const KEEP_REACH: f32 = 32.0;

/// 撒进火里的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toss {
    /// 一点矿粉：直接按矿变色，矿石不消耗。
    Ore(Flame),
    /// 一把散土碎石：消耗一个，探地下的矿。
    Soil,
}

/// 名为 `item` 的物品撒进火里算什么；撒不了返回 `None`。
pub fn toss(item: &str) -> Option<Toss> {
    let ore = FLAMES.iter().find(|f| f.ore_item == item);
    ore.map(|f| Toss::Ore(*f))
        .or_else(|| SOILS.contains(&item).then_some(Toss::Soil))
}

/// 探查的水平半径，格。
pub const SURVEY_RADIUS: i32 = 16;
/// 探查从篝火往下多少格。
pub const SURVEY_DEPTH: i32 = 48;

/// 这个方块是不是篝火，变了色的也算。
pub fn is_campfire(name: &str) -> bool {
    name == CAMPFIRE || FLAMES.iter().any(|f| f.fire == name)
}

/// 篝火脚下的矿对应的火色，多的在前，一样多按 [`FLAMES`] 的顺序。没加载的区块当作没有矿。
pub fn survey(world: &dyn BlockAccess, reg: &dyn BlockRegistry, at: BlockPos) -> Vec<Flame> {
    survey_with(|f| reg.lookup(f.ore_block), |p| world.block(p), at)
}

/// 同 [`survey`]，编号与读方块由调用方给出。
pub fn survey_with(
    ore_id: impl Fn(&Flame) -> Option<BlockId>,
    block_at: impl Fn(BlockPos) -> Option<BlockId>,
    at: BlockPos,
) -> Vec<Flame> {
    let ids = FLAMES.map(|f| ore_id(&f));
    let mut counts = [0_u32; FLAMES.len()];
    let r = SURVEY_RADIUS;
    for y in -SURVEY_DEPTH..=0 {
        for z in -r..=r {
            for x in -r..=r {
                let Some(block) = block_at(at.offset([x, y, z])) else {
                    continue;
                };
                if let Some(i) = ids.iter().position(|id| *id == Some(block)) {
                    counts[i] += 1;
                }
            }
        }
    }
    let mut found: Vec<usize> = (0..FLAMES.len()).filter(|&i| counts[i] > 0).collect();
    found.sort_by_key(|&i| std::cmp::Reverse(counts[i]));
    found.into_iter().map(|i| FLAMES[i]).collect()
}

/// 登记篝火和各种火色，返回它们的编号。
pub fn register_campfire_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let textures = slots.solid(CAMPFIRE, TextureLayout::Cube)?.textures;
    let plain = std::iter::once((CAMPFIRE, [0xff, 0xb2, 0x5a]));
    plain
        .chain(FLAMES.iter().map(|f| (f.fire, f.color)))
        .map(|(name, color)| {
            let mut def = BlockDef::solid(name, textures[0]);
            def.textures = textures;
            def.solid = false;
            def.opaque = false;
            def.needs_support = true;
            def.usable = true;
            def.break_ms = 400;
            (def.emission, def.emission_color) = (14, color);
            reg.register(def)
        })
        .collect()
}
