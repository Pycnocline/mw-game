//! 超平坦预设：一层基岩、石头、泥土和草皮，没有洞穴、矿、树和水。
//!
//! 给开发者搭建展示场地用，生成结果只由坐标决定。预设名见 [`FLAT_PRESET`]。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::LatticeClimate;
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;
use crate::terrain::HeightSource;

/// 存档里钉选超平坦预设的名称。
pub const FLAT_PRESET: &str = "flat";

/// 超平坦地表最高实心方块的 y。
pub const FLAT_SURFACE: i64 = 64;

/// 到处一样高的高度来源。
#[derive(Clone, Copy, Debug)]
pub struct FlatHeight(pub i64);

impl HeightSource for FlatHeight {
    fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
        self.0
    }
}

/// 基岩、石头、泥土、草皮四层。
pub struct FlatStage;

impl Stage for FlatStage {
    fn name(&self) -> &'static str {
        "flat"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        let top = ctx.height.surface(ctx.seed, ox, oz);
        for y in oy..oy + SIZE {
            let b = match y {
                _ if y <= 0 => p.bedrock,
                _ if y < top - 3 => p.stone,
                _ if y < top => p.dirt,
                _ if y == top => p.grass,
                _ => continue,
            };
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    chunk.set(x, y, z, b);
                }
            }
        }
    }
}

impl WorldGen {
    /// 超平坦预设。出生点由调用方按 [`FLAT_SURFACE`] 自定。
    pub fn flat(seed: i64, palette: Palette) -> Self {
        let deposits = ScatteredDeposits::native_default(&palette);
        WorldGen {
            seed,
            palette,
            height: Box::new(FlatHeight(FLAT_SURFACE)),
            climate: Box::new(LatticeClimate::default()),
            deposits: Box::new(deposits),
            stages: vec![Box::new(FlatStage)],
            columns: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Coord;
    use mw_world::{ChunkPos, LocalPos, Registry};

    fn at(c: &mw_world::Chunk, y: u8) -> mw_world::BlockId {
        c.get(LocalPos { x: 3, y, z: 5 })
    }

    #[test]
    fn layers_are_identical_everywhere() {
        let mut reg = Registry::new();
        let pal = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::flat(7, pal.clone());
        let top_cy = FLAT_SURFACE.div_euclid(SIZE) as Coord;
        let top_y = FLAT_SURFACE.rem_euclid(SIZE) as u8;
        for (cx, cz) in [(0, 0), (-5, 9), (100, -100)] {
            let c = gen.chunk(ChunkPos::new(cx, top_cy, cz));
            assert_eq!(at(&c, top_y), pal.grass);
            assert_eq!(at(&c, top_y + 1), pal.air);
            let below = gen.chunk(ChunkPos::new(cx, top_cy - 1, cz));
            assert_eq!(at(&below, 15), pal.dirt);
        }
        let ground = gen.chunk(ChunkPos::new(0, 0, 0));
        assert_eq!(at(&ground, 0), pal.bedrock);
        assert_eq!(at(&ground, 1), pal.stone);
    }
}
