//! 不生成区块就取远处地表：供远景类画面使用，和世界生成用同一套规则。
use crate::VoxelGame;
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::envelope::{column_bed, column_envelope, ColumnEnvelope};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::trees::canopy_in;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::water_tone::water_tone;
use mw_worldgen::{Palette, WorldGen, FLAT_PRESET, FLAT_SURFACE};

/// 高于这里不长树。
const TREE_LINE: i64 = 150;

/// 一个世界的远处地表取样器。可以挪到后台线程里用。
pub struct FarTerrain {
    gen: WorldGen,
    names: Registry,
    /// 超平坦：到处是同一高度的草地，没有树。
    flat: bool,
}

impl FarTerrain {
    /// 海面那一格的高度。
    pub const SEA: i64 = SEA_LEVEL;

    fn new(seed: i64, flat: bool, version: u32) -> Option<Self> {
        let mut names = Registry::new();
        let palette = Palette::register(&mut names).ok()?;
        let gen = if version == 2 {
            WorldGen::standard_v2(seed, palette)
        } else {
            WorldGen::standard(seed, palette)
        };
        Some(Self { gen, names, flat })
    }

    /// 这一列从上往下看到的第一个方块：`(y, 方块名)`。不含树木、建筑和玩家改动。
    pub fn column(&self, x: i64, z: i64) -> (i64, &str) {
        if self.flat {
            return (FLAT_SURFACE, "base:grass");
        }
        let (y, id) = self.column_envelope(x, z).base_top;
        (y, self.name(id))
    }

    /// 这一列的原始高度包络，供 v2 远景消费可选桥跨、下探提示与水色覆盖。
    pub fn column_envelope(&self, x: i64, z: i64) -> ColumnEnvelope {
        if self.flat {
            let grass = self
                .names
                .lookup("base:grass")
                .unwrap_or(self.gen.palette.stone);
            return ColumnEnvelope {
                base_top: (FLAT_SURFACE, grass),
                bridge_span: None,
                carve_hint: None,
                water_tone_override: None,
            };
        }
        column_envelope(&self.gen.ctx(), x, z)
    }

    /// 这一列水面以下的样子：水底地面的 `(y, 方块名)` 和水色编号。
    pub fn under_water(&self, x: i64, z: i64) -> (i64, &str, u8) {
        let ctx = self.gen.ctx();
        let (y, id) = column_bed(&ctx, x, z);
        let tone = water_tone(ctx.climate.biome(ctx.seed, x, z));
        (y, self.name(id), tone)
    }

    /// 这一列的地面高度，水下是水底。
    pub fn bed(&self, x: i64, z: i64) -> i64 {
        let ctx = self.gen.ctx();
        ctx.height.surface(ctx.seed, x, z)
    }

    /// 以 `(x, z)` 为西北角、边长 `size` 的一小块上的树冠：`(顶面 y, 树叶名)`。
    /// 是按掷点估的，用来画远处树林的廓形，不保证和走近后逐棵一致。
    pub fn canopy(&self, x: i64, z: i64, size: i64) -> Option<(i64, &str)> {
        if self.flat {
            return None;
        }
        let ctx = self.gen.ctx();
        let (cx, cz) = (x + size / 2, z + size / 2);
        let ground = ctx.height.surface(ctx.seed, cx, cz);
        if ground <= SEA_LEVEL + 1 || ground >= TREE_LINE {
            return None;
        }
        let biome = ctx.climate.biome(ctx.seed, cx, cz);
        let (rise, leaves) = canopy_in(&ctx, biome, x, z, size)?;
        // 陡坡上不长树，和生成时一样。
        let steep = [(x, z), (x + size, z + size)]
            .into_iter()
            .any(|(x, z)| (ctx.height.surface(ctx.seed, x, z) - ground).abs() > 3);
        if steep {
            return None;
        }
        Some((ground + rise, self.name(leaves)))
    }

    fn name(&self, id: BlockId) -> &str {
        self.names.def(id).map_or("base:stone", |d| d.name.as_str())
    }
}

impl VoxelGame {
    /// 当前世界的远处地表。只有默认或超平坦预设的主世界给得出来，其余返回 `None`；
    /// 联机时还要服务端给了种子。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        if let Some(edits) = &self.remote_edits {
            let (seed, version, flat) = edits.far.filter(|_| self.active_dimension().is_main())?;
            return FarTerrain::new(seed, flat, version);
        }
        let (version, preset) = self.generator();
        let flat = preset == FLAT_PRESET;
        let usual = (preset == DEFAULT_PRESET || flat) && matches!(version, 1 | 2);
        if !usual || !self.active_dimension().is_main() {
            return None;
        }
        FarTerrain::new(self.seed(), flat, version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_worldgen::terrain::{HeightSource, LayeredTerrain};

    #[test]
    fn columns_follow_the_generator() {
        let far = FarTerrain::new(42, false, 1).unwrap();
        let far_v2 = FarTerrain::new(42, false, 2).unwrap();
        for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
            let (y, name) = far.column(x, z);
            let ground = LayeredTerrain::default().surface(42, x, z);
            assert_eq!(y, ground.max(SEA_LEVEL), "{name}");
            assert_eq!(far.column_envelope(x, z), far_v2.column_envelope(x, z));
        }
    }

    #[test]
    fn flat_worlds_stay_flat_far_away() {
        let far = FarTerrain::new(42, true, 1).unwrap();
        for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
            assert_eq!(far.column(x, z), (FLAT_SURFACE, "base:grass"));
            assert_eq!(far.canopy(x, z, 4), None);
        }
    }

    #[test]
    fn some_land_cells_carry_a_canopy_above_the_ground() {
        let far = FarTerrain::new(42, false, 1).unwrap();
        let mut found = 0;
        for x in (-800..800).step_by(64) {
            for z in (-800..800).step_by(64) {
                if let Some((top, name)) = far.canopy(x, z, 4) {
                    assert!(top > far.column(x + 2, z + 2).0, "{name}");
                    assert!(name.contains("leaves"), "{name}");
                    found += 1;
                }
            }
        }
        assert!(found > 0);
    }
}
