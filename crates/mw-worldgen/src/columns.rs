//! 整列共用的地表数据：高度和生态只由种子与水平坐标决定，上下各层区块、同一区块的各个阶段
//! 都会反复问同一列，所以按区块列算一次存下来，由 [`crate::WorldGen::chunk`] 自动使用。

use crate::access::SIZE;
use crate::climate::{Biome, ClimateSource};
use crate::province::{LandformProvince, ProvinceSource};
use crate::terrain::HeightSource;
use mw_world::ChunkPos;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// 一个区块列的格数。
const AREA: usize = (SIZE * SIZE) as usize;
/// 每一代最多保存的区块列数；同时在存的不超过两倍，约 10 MiB。
const PER_GENERATION: usize = 4096;

/// 一个区块列的地表，用到哪一项才算哪一项。下标是 `z * 16 + x`。
#[derive(Default)]
struct Tile {
    heights: OnceLock<Box<[i32; AREA]>>,
    biomes: OnceLock<Box<[Biome; AREA]>>,
    provinces: OnceLock<Box<[LandformProvince; AREA]>>,
}

type Tiles = HashMap<(i64, i64), Arc<Tile>>;

/// 新旧两代：新的一代满了就整代替换旧的，还在用的列会从旧代移过来。
#[derive(Default)]
struct Generations {
    now: Tiles,
    old: Tiles,
}

/// 各线程共用的地表缓存，属于一个生成器。
#[derive(Default)]
pub struct ColumnCache(Mutex<Generations>);

impl ColumnCache {
    fn tile(&self, at: (i64, i64)) -> Arc<Tile> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tile) = held.now.get(&at) {
            return Arc::clone(tile);
        }
        if held.now.len() >= PER_GENERATION {
            held.old = std::mem::take(&mut held.now);
        }
        let tile = held.old.remove(&at).unwrap_or_default();
        held.now.insert(at, Arc::clone(&tile));
        tile
    }

    /// 查询 `(x, z)` 所在列的地貌省，按区块列惰性缓存（每瓦片 256 B）。
    pub fn province(
        &self,
        source: &dyn ProvinceSource,
        seed: i64,
        x: i64,
        z: i64,
    ) -> LandformProvince {
        let tile = self.tile((x.div_euclid(SIZE), z.div_euclid(SIZE)));
        let at = (z.rem_euclid(SIZE) * SIZE + x.rem_euclid(SIZE)) as usize;
        tile.provinces
            .get_or_init(|| fill(x, z, |px, pz| source.sample(seed, px, pz).province))[at]
    }
}

/// 生成一个区块时看到的高度和生态：本区块与四周八个区块列走缓存，更远的直接计算。
pub(crate) struct Columns<'a> {
    seed: i64,
    height: &'a dyn HeightSource,
    climate: &'a dyn ClimateSource,
    cache: &'a ColumnCache,
    /// 西北角那一列的编号。
    corner: (i64, i64),
    near: [OnceLock<Arc<Tile>>; 9],
}

impl<'a> Columns<'a> {
    pub fn new(
        seed: i64,
        height: &'a dyn HeightSource,
        climate: &'a dyn ClimateSource,
        cache: &'a ColumnCache,
        pos: ChunkPos,
    ) -> Self {
        Columns {
            seed,
            height,
            climate,
            cache,
            corner: (i64::from(pos.x) - 1, i64::from(pos.z) - 1),
            near: Default::default(),
        }
    }

    /// 该格所在的区块列和列内下标；不在附近或种子不同时没有。
    fn find(&self, seed: i64, x: i64, z: i64) -> Option<(&Tile, usize)> {
        let (dx, dz) = (
            x.div_euclid(SIZE) - self.corner.0,
            z.div_euclid(SIZE) - self.corner.1,
        );
        if seed != self.seed || !(0..3).contains(&dx) || !(0..3).contains(&dz) {
            return None;
        }
        let tile = self.near[(dz * 3 + dx) as usize]
            .get_or_init(|| self.cache.tile((self.corner.0 + dx, self.corner.1 + dz)));
        let at = z.rem_euclid(SIZE) * SIZE + x.rem_euclid(SIZE);
        Some((tile, at as usize))
    }
}

/// 逐格算出 `(x, z)` 所在区块列的一项数据。
fn fill<T>(x: i64, z: i64, of: impl Fn(i64, i64) -> T) -> Box<[T; AREA]> {
    let (ox, oz) = (x.div_euclid(SIZE) * SIZE, z.div_euclid(SIZE) * SIZE);
    Box::new(std::array::from_fn(|i| {
        let i = i as i64;
        of(ox + i % SIZE, oz + i / SIZE)
    }))
}

impl HeightSource for Columns<'_> {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        let direct = |x, z| self.height.surface(seed, x, z);
        let small = |x, z| i32::try_from(direct(x, z)).expect("地表高度在世界坐标范围内");
        match self.find(seed, x, z) {
            Some((tile, at)) => i64::from(tile.heights.get_or_init(|| fill(x, z, small))[at]),
            None => direct(x, z),
        }
    }
}

impl ClimateSource for Columns<'_> {
    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
        self.climate.tiers(seed, x, z)
    }

    fn node_spacing(&self) -> i64 {
        self.climate.node_spacing()
    }

    fn alternate(&self, seed: i64, x: i64, z: i64) -> bool {
        self.climate.alternate(seed, x, z)
    }

    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        let direct = |x, z| self.climate.biome(seed, x, z);
        match self.find(seed, x, z) {
            Some((tile, at)) => tile.biomes.get_or_init(|| fill(x, z, direct))[at],
            None => direct(x, z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::LatticeClimate;
    use crate::terrain::LayeredTerrain;

    #[test]
    fn cached_columns_match_the_sources_near_and_far() {
        let (height, climate) = (LayeredTerrain::default(), LatticeClimate::default());
        let cache = ColumnCache::default();
        for pos in [ChunkPos::new(-1, 0, 2), ChunkPos::new(-1, 5, 2)] {
            let c = Columns::new(7, &height, &climate, &cache, pos);
            for x in -60..40 {
                for z in 0..80 {
                    assert_eq!(c.surface(7, x, z), height.surface(7, x, z), "{x} {z}");
                    assert_eq!(c.biome(7, x, z), climate.biome(7, x, z), "{x} {z}");
                }
            }
            assert_eq!(c.surface(8, -5, 40), height.surface(8, -5, 40), "别的种子");
        }
        assert_eq!(cache.0.lock().unwrap().now.len(), 9, "上下层共用同一批");
    }

    #[test]
    fn old_columns_are_dropped_but_ones_in_use_survive() {
        let cache = ColumnCache::default();
        let kept = cache.tile((0, 0));
        for i in 1..3 * PER_GENERATION as i64 {
            cache.tile((i, 0));
            if i % 1000 == 0 {
                assert!(Arc::ptr_eq(&kept, &cache.tile((0, 0))));
            }
        }
        let held = cache.0.lock().unwrap();
        assert!(held.now.len() + held.old.len() <= 2 * PER_GENERATION);
    }

    #[test]
    fn province_cache_is_compact_and_matches_source() {
        use crate::province::LayeredProvinces;

        assert_eq!(std::mem::size_of::<LandformProvince>(), 1);
        assert!(std::mem::size_of::<[LandformProvince; AREA]>() * 2 * PER_GENERATION <= 2 << 20);
        let cache = ColumnCache::default();
        let src = LayeredProvinces::default();
        for x in [-640, -17, 0, 120, 720] {
            for z in [-520, -1, 0, 340, 810] {
                assert_eq!(
                    cache.province(&src, 42, x, z),
                    src.sample(42, x, z).province
                );
            }
        }
    }
}
