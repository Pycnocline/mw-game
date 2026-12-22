//! 远外域地形：本土的起伏与洞穴，风化层地表，远外域矿表的矿床与零散矿点。

use mw_oredist::{builtin_tables, RegionDeposits, RegionTable, ScatterStage};
use mw_world::AIR;
use mw_worldgen::hash::{below, hash2};
use mw_worldgen::palette::BlockId;
use mw_worldgen::{ChunkAccess, GenCtx, Palette, Stage, WorldGen};

/// 远外域在生成器目录里的预设名。
pub const FAR_PRESET: &str = "far";
/// 远外域的维度标识。
pub const FAR_DIMENSION: &str = "base:far";

/// 保留自标准生成器的阶段；树木、花草和本土特产在外域没有。
const KEPT: [&str; 5] = ["terrain", "caves", "lava", "ores", "support"];
/// 暂不生成的矿床：铀矿还没有对应物品，挖了什么也得不到。
const SKIPPED: &str = "far_uranium";

/// 按种子造远外域生成器。
pub fn far_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    let table = far_table()?;
    let resolve = |name: &str| block(&palette, name);
    let deposits = RegionDeposits::standard(&table, &resolve).map_err(|e| e.to_string())?;
    let trace = block(&palette, "ore_nickel").ok_or("方块表里没有镍矿")?;
    let scatter = ScatterStage::from_table(&table, trace).map_err(|e| e.to_string())?;
    let skin = Regolith::new(&palette)?;
    let mut gen = WorldGen::standard(seed, palette);
    gen.deposits = Box::new(deposits);
    gen.stages.retain(|s| KEPT.contains(&s.name()));
    gen.insert_after("ores", Box::new(scatter));
    gen.insert_after("lava", Box::new(skin));
    Ok(gen)
}

/// `(x, z)` 四周 `reach` 格内最近的钨矿床中心；没有返回 `None`。`gen` 须是 [`far_world`] 造的。
pub fn nearest_tungsten(gen: &WorldGen, x: i64, z: i64, reach: i64) -> Option<(i64, i64)> {
    let ore = gen.palette.outer.block("ore_tungsten")?;
    let ctx = gen.ctx();
    let kinds = ctx.deposits.kinds();
    ctx.deposits
        .anchors_in(
            ctx.seed,
            ctx.height,
            x - reach,
            z - reach,
            x + reach,
            z + reach,
        )
        .into_iter()
        .filter(|d| kinds[d.kind].main.0 == ore)
        .map(|d| (d.x, d.z))
        .min_by_key(|&(dx, dz)| ((dx - x).pow(2) + (dz - z).pow(2), dx, dz))
}

/// 生效的远外域矿表。
fn far_table() -> Result<RegionTable, String> {
    let mut table = builtin_tables()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|t| t.region == "far")
        .ok_or("缺少远外域矿表")?;
    table.kinds.retain(|k| k.id != SKIPPED);
    Ok(table)
}

/// 矿表里的名称对应到方块表。没有专用露头方块的矿床，露头就用它的矿石。
fn block(p: &Palette, name: &str) -> Option<BlockId> {
    const PLAIN: [&str; 8] = mw_worldgen::palette::ORE_NAMES;
    let ore = |kind: &str| PLAIN.iter().position(|n| *n == kind).map(|i| p.ore[i]);
    if let Some(found) = p.outer.block(name) {
        return Some(found);
    }
    name.strip_prefix("ore_")
        .or_else(|| name.strip_prefix("outcrop_"))
        .and_then(ore)
}

/// 把地表几层土石换成风化层。放在矿体之前，矿脉仍只长在岩石里。
struct Regolith {
    top: BlockId,
    under: BlockId,
    ground: Vec<BlockId>,
    water: Vec<BlockId>,
}

/// 风化层的厚度，格。
const SKIN: i64 = 4;

impl Regolith {
    fn new(p: &Palette) -> Result<Self, String> {
        let outer = |n: &str| p.outer.block(n).ok_or_else(|| format!("方块表里没有 {n}"));
        let mut ground = vec![
            p.stone,
            p.dirt,
            p.grass,
            p.sand,
            p.red_sand,
            p.gravel,
            p.snow,
            p.decor.clay,
            p.decor.silt,
            p.decor.permafrost,
            p.decor.limestone,
            p.decor.sandstone,
            p.decor.moss_stone,
            p.land.topsoil_loam,
        ];
        ground.extend((0..mw_worldgen::land::SURFACE_NAMES.len()).map(|i| p.land.surface_at(i)));
        Ok(Self {
            water: vec![p.water, p.decor.ice],
            top: outer("regolith_t2")?,
            under: outer("regolith_t1")?,
            ground,
        })
    }
}

impl Stage for Regolith {
    fn name(&self) -> &'static str {
        "regolith"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let size = mw_worldgen::access::SIZE;
        // 外域是干的：本土地形灌进来的水全部抽走。
        for z in oz..oz + size {
            for x in ox..ox + size {
                for y in oy..oy + size {
                    if chunk.get(x, y, z).is_some_and(|b| self.water.contains(&b)) {
                        chunk.set(x, y, z, AIR);
                    }
                }
            }
        }
        for z in oz..oz + size {
            for x in ox..ox + size {
                let h = ctx.height.surface(ctx.seed, x, z);
                for y in (h - SKIN).max(oy)..=h.min(oy + size - 1) {
                    if !chunk.get(x, y, z).is_some_and(|b| self.ground.contains(&b)) {
                        continue;
                    }
                    let patchy = below(hash2(ctx.seed, 0xFA4, x, z), 100) < 12;
                    let skin = if y == h && !patchy {
                        self.top
                    } else {
                        self.under
                    };
                    chunk.set(x, y, z, skin);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{ChunkPos, Registry};

    fn world(seed: i64) -> (WorldGen, Palette) {
        let p = Palette::register(&mut Registry::new()).unwrap();
        (far_world(seed, p.clone()).unwrap(), p)
    }

    #[test]
    fn keeps_only_the_outer_stages() {
        let (gen, _) = world(7);
        assert_eq!(
            gen.stage_names(),
            [
                "terrain",
                "caves",
                "lava",
                "regolith",
                "ores",
                "region-scatter",
                "support"
            ]
        );
    }

    /// 出生点附近找得到钨矿床，矿床深处是钨矿，地表是风化层、没有草。
    #[test]
    fn has_tungsten_below_and_regolith_on_top() {
        let (gen, p) = world(7);
        let tungsten = p.outer.block("ore_tungsten").unwrap();
        let top = p.outer.block("regolith_t2").unwrap();
        let (x, z) = nearest_tungsten(&gen, 0, 0, 512).expect("512 格内有钨矿床");
        let (mut ore, mut skin, mut grass, mut wet) = (0, 0, 0, 0);
        for cx in -1..=1 {
            for cz in -1..=1 {
                for y in 0..8 {
                    let pos = ChunkPos::new((x >> 4) as i32 + cx, y, (z >> 4) as i32 + cz);
                    for (_, b) in gen.chunk(pos).iter() {
                        ore += usize::from(b == tungsten);
                        skin += usize::from(b == top);
                        grass += usize::from(b == p.grass);
                        wet += usize::from(b == p.water);
                    }
                }
            }
        }
        assert!(ore > 50, "钨矿 {ore}");
        assert!(skin > 500, "风化层 {skin}");
        assert_eq!((grass, wet), (0, 0));
    }
}
