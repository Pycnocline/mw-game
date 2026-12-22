//! 不生成区块就取远处地表：供远景类画面使用，和世界生成用同一套规则。
use crate::VoxelGame;
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::stages::top_of_column;
use mw_worldgen::versioning::{GeneratorPin, DEFAULT_PRESET};
use mw_worldgen::{Palette, WorldGen};

/// 一个世界的远处地表取样器。可以挪到后台线程里用。
pub struct FarTerrain {
    gen: WorldGen,
    names: Registry,
}

impl FarTerrain {
    fn new(seed: i64) -> Option<Self> {
        let mut names = Registry::new();
        let palette = Palette::register(&mut names).ok()?;
        Some(Self {
            gen: WorldGen::standard(seed, palette),
            names,
        })
    }

    /// 这一列从上往下看到的第一个方块：`(y, 方块名)`。不含树木、建筑和玩家改动。
    pub fn column(&self, x: i64, z: i64) -> (i64, &str) {
        let (y, id) = top_of_column(&self.gen.ctx(), x, z);
        let name = self.names.def(id).map_or("base:stone", |d| d.name.as_str());
        (y, name)
    }
}

impl VoxelGame {
    /// 当前世界的远处地表。只有本地的默认预设主世界给得出来，其余返回 `None`。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        let (version, preset) = self.generator();
        let usual = preset == DEFAULT_PRESET && version == GeneratorPin::default().version;
        if !usual || !self.active_dimension().is_main() || self.remote_edits.is_some() {
            return None;
        }
        FarTerrain::new(self.seed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_worldgen::terrain::HeightSource;
    use mw_worldgen::terrain::{LayeredTerrain, SEA_LEVEL};

    #[test]
    fn columns_follow_the_generator() {
        let far = FarTerrain::new(42).unwrap();
        for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
            let (y, name) = far.column(x, z);
            let ground = LayeredTerrain::default().surface(42, x, z);
            assert_eq!(y, ground.max(SEA_LEVEL), "{name}");
        }
    }
}
