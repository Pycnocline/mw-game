//! 普通世界里的地下遗迹：沿用分层遗迹的布局，换成底座能走通的版本。
//!
//! 与扩展档的区别：档案柜换成柱子（底座没有勘探层），暗门换成裂纹砖，每层到达房里是一圈可以
//! 跳着上下的台阶，地表标记移到井口外的四角。宝箱是单独的方块，第一次打开时按种子与坐标定内容。

use crate::{
    anchor_in_cell, plan_ruin, ruin_anchors_in, ruin_block_at, ruin_reach, Anchor, LootStack,
    Rolls, RuinBlock, RuinBlocks, RuinConfig, RuinPlan, SeededRolls,
};
use mw_world::BlockId;
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::{access::SIZE, ChunkAccess, GenCtx, Palette, Stage, WorldGen};

/// 宝箱方块名。挖不动，打开后变成普通箱子。
pub const CHEST_BLOCK: &str = "base:ruin_sealed_chest";

/// 台阶绕井心一圈的次序，首尾相邻。
const SPIRAL: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];
/// 层板深度：地表井口记 0，其下四层每层 5 格。
const PLATES: [i64; 5] = [0, 9, 14, 19, 24];

fn room_center(a: Anchor, room: u8) -> (i64, i64) {
    let at = |n: u8| i64::from(n) * 6 + 3 - ruin_reach();
    (a.x + at(room % 3), a.z + at(room / 3))
}

/// 这一格在底座版遗迹里是什么；`None` 保留原地形。
pub fn home_block_at(p: &RuinPlan, r: &dyn Rolls, x: i64, y: i64, z: i64) -> Option<RuinBlock> {
    let a = p.anchor;
    let depth = a.surface.checked_sub(y)?;
    // 井口上方：只留四角的残标，井口整个敞开。
    if (-3..0).contains(&depth) {
        let (dx, dz) = (x - a.x, z - a.z);
        if dx.abs() == 2 && dz.abs() == 2 {
            return Some(RuinBlock::Marker);
        }
        return (dx.abs() <= 1 && dz.abs() <= 1).then_some(RuinBlock::Air);
    }
    // 台阶：从下层地面一级一级升到上层层板。
    for (k, layer) in p.layers.iter().enumerate() {
        let (top, floor) = (PLATES[k], PLATES[k + 1]);
        if depth <= top || depth >= floor {
            continue;
        }
        let (cx, cz) = room_center(a, layer.arrival);
        let step = (floor - 1 - depth) as usize % SPIRAL.len();
        if (x - cx, z - cz) == SPIRAL[step] {
            return Some(RuinBlock::Stair);
        }
    }
    match ruin_block_at(p, r, x, y, z)? {
        RuinBlock::Stair => Some(RuinBlock::Air),
        RuinBlock::Archive(_) => Some(RuinBlock::Pillar),
        RuinBlock::HiddenDoor => Some(RuinBlock::BrickCracked),
        other => Some(other),
    }
}

/// 在 `trees` 之后插入的生成阶段。
pub struct HomeRuinStage {
    cfg: RuinConfig,
    blocks: RuinBlocks,
}

impl HomeRuinStage {
    /// 用调色板里已登记的遗迹方块组装；缺任一方块时返回 `None`。
    pub fn from_palette(palette: &Palette) -> Option<Self> {
        let o = |name| palette.outer.block(name);
        let brick_cracked: BlockId = o("ruin_brick_cracked")?;
        let pillar = o("ruin_pillar")?;
        Some(HomeRuinStage {
            cfg: RuinConfig::default(),
            blocks: RuinBlocks {
                air: palette.air,
                brick: o("ruin_brick")?,
                brick_cracked,
                floor: o("ruin_floor")?,
                pillar,
                stair: o("ruin_stair")?,
                chest: o("ruin_sealed_chest")?,
                marker: o("ruin_marker")?,
                doors: [o("ruin_door_t1")?, o("ruin_door_t2")?, o("ruin_door_t3")?],
                hidden_door: brick_cracked,
                archives: [pillar; 3],
            },
        })
    }
}

impl Stage for HomeRuinStage {
    fn name(&self) -> &'static str {
        "home-ruins"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let cell = self.cfg.cell;
        let rolls = SeededRolls { seed: ctx.seed };
        // 足迹整个落在自己的单元里，只需看区块盖到的单元。
        let span = |o: i64| o.div_euclid(cell)..=(o + SIZE - 1).div_euclid(cell);
        let d = ruin_reach();
        for cx in span(ox) {
            for cz in span(oz) {
                let Some(a) = anchor_in_cell(&self.cfg, &rolls, ctx.height, ctx.seed, cx, cz)
                else {
                    continue;
                };
                let (y0, y1) = (a.surface - 24, a.surface + 3);
                if oy > y1 || oy + SIZE <= y0 {
                    continue;
                }
                let xs = ox.max(a.x - d)..=(ox + SIZE - 1).min(a.x + d);
                let zs = oz.max(a.z - d)..=(oz + SIZE - 1).min(a.z + d);
                if xs.is_empty() || zs.is_empty() {
                    continue;
                }
                let plan = plan_ruin(a, &rolls, cx, cz);
                for y in oy.max(y0).max(1)..=(oy + SIZE - 1).min(y1) {
                    for z in zs.clone() {
                        for x in xs.clone() {
                            if let Some(b) = home_block_at(&plan, &rolls, x, y, z) {
                                chunk.set(x, y, z, self.blocks.id(b));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `pos` 处生成器放的宝箱应装的东西（底座物品名不带命名空间）；不是生成器放箱子的位置时为空。
pub fn home_chest_loot(seed: i64, height: &dyn HeightSource, pos: [i64; 3]) -> Vec<LootStack> {
    let cfg = RuinConfig::default();
    let rolls = SeededRolls { seed };
    let [x, y, z] = pos;
    for a in ruin_anchors_in(&cfg, seed, height, [x, z], [x, z]) {
        let plan = plan_ruin(
            a,
            &rolls,
            a.x.div_euclid(cfg.cell),
            a.z.div_euclid(cfg.cell),
        );
        if ruin_block_at(&plan, &rolls, x, y, z) != Some(RuinBlock::Chest) {
            continue;
        }
        let layer = (a.surface - y - 4) / 5 + 1;
        return layer_loot(&rolls, pos, layer as u8);
    }
    Vec::new()
}

/// 各层的物品表：（物品，最少，最多，出现的万分率）。越深越好。
type Table = &'static [(&'static str, u32, u32, u16)];
const LOOT: [Table; 4] = [
    &[
        ("torch", 4, 10, 10000),
        ("coal", 2, 6, 7000),
        ("stick", 2, 8, 5000),
        ("berry", 2, 5, 6000),
        ("copper_ingot", 1, 3, 4000),
    ],
    &[
        ("copper_ingot", 3, 8, 10000),
        ("torch", 4, 10, 6000),
        ("roast_meat", 2, 4, 6000),
        ("iron_ingot", 1, 3, 4000),
        ("copper_pick", 1, 1, 1500),
    ],
    &[
        ("iron_ingot", 2, 6, 10000),
        ("coal", 4, 10, 7000),
        ("roast_meat", 2, 5, 6000),
        ("glass", 3, 8, 4000),
        ("iron_shovel", 1, 1, 1500),
        ("bucket", 1, 1, 2000),
    ],
    &[
        ("iron_ingot", 6, 12, 10000),
        ("iron_block", 1, 2, 3000),
        ("iron_pick", 1, 1, 4000),
        ("iron_axe", 1, 1, 2500),
        ("frame_pack", 1, 1, 2000),
        ("roast_meat", 3, 6, 6000),
    ],
];

fn layer_loot(r: &dyn Rolls, [x, y, z]: [i64; 3], layer: u8) -> Vec<LootStack> {
    let Some(table) = usize::from(layer).checked_sub(1).and_then(|i| LOOT.get(i)) else {
        return Vec::new();
    };
    table
        .iter()
        .zip(0u32..)
        .filter_map(|(&(item, min, max, chance), slot)| {
            if r.roll(0x5255_0400 + slot, x, y, z) >= chance {
                return None;
            }
            let extra = u32::from(r.roll(0x5255_0500 + slot, x, y, z)) % (max - min + 1);
            Some(LootStack {
                item,
                count: min + extra,
            })
        })
        .collect()
}

/// 给默认预设的生成器接上地下遗迹；其他预设原样返回。单机和服务端共用。
pub fn dress_home(mut gen: WorldGen, preset: &str) -> WorldGen {
    if preset == DEFAULT_PRESET {
        if let Some(stage) = HomeRuinStage::from_palette(&gen.palette) {
            gen.insert_after("trees", Box::new(stage));
        }
    }
    gen
}
