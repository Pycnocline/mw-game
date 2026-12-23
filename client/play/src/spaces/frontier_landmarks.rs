//! `"frontier"` 预设下的远景高塔与奇观轮廓对接 `mw-landmark`。
//!
//! 仅在 `"frontier"` 预设下通过纯坐标、零区块加载的 [`mw_sites::sites_in_rect`]
//! 查询 `Tier 1B` 高塔与预留 `Tier 0` 奇观的 [`CoarseBox`] 剪影，转换为 [`Cells`]
//! 后交由 [`Landmarks`] 执行两档粗网格化与已加载真区块剔除。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use mw_landmark::{Cells, Landmarks, Name};
use mw_sites::{sites_in_rect, CoarseBox, ExclusionSet, FRONTIER_PRESET};
use mw_stream::ChunkStreamer;
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use std::collections::BTreeMap;

/// 与 `spaces::landmark` 巨型建筑编号段严格错开（`3 << 30` vs `(3 << 30) + (1 << 28)`）。
const FRONTIER_FIRST_ID: u32 = (3 << 30) + (1 << 28);
/// 相机水平移动至少这么多格才重新查询 `sites_in_rect`。
const REFRESH_STEP: i64 = 64;
/// 远景站点查询半径上下限（格）。
const MIN_QUERY_RADIUS: i64 = 256;
const MAX_QUERY_RADIUS: i64 = 768;

/// 静态远景名称映射（严格匹配 `mw_landmark::Name` 生命周期要求）。
pub(crate) const fn site_label(tier: u8, archetype: u16) -> &'static str {
    match (tier, archetype) {
        (0, _) => "frontier_wonder",
        (2, 0) => "frontier_tower_cantilever_beacon",
        (2, 1) => "frontier_tower_spiral_observatory",
        (2, 2) => "frontier_tower_canyon_viaduct",
        (2, 3) => "frontier_tower_geothermal_spire",
        (2, 4) => "frontier_tower_chain_skywatch",
        _ => "frontier_site",
    }
}

/// 将 `CoarseBox` 语义着色索引映射为注册表中的底座方块。
fn shade_block(registry: &Registry, shade: u8) -> Option<BlockId> {
    let primary = match shade {
        0 => "base:stone",
        1 => "base:cobble",
        2 => "base:planks",
        3 => "base:iron_block",
        4 => "base:copper_block",
        5 => "base:cloth_blue",
        6 => "base:cloth_red",
        7 => "base:cooled_basalt",
        _ => "base:stone",
    };
    registry
        .lookup(primary)
        .or_else(|| registry.lookup("base:stone"))
        .or_else(|| registry.lookup("base:cobble"))
}

/// 将一组粗粒度 `CoarseBox` 剪影转换为去重后的外壳 `Cells`（零区块加载）。
pub(crate) fn silhouette_to_cells(boxes: &[CoarseBox], registry: &Registry) -> Cells {
    let mut map: BTreeMap<[i32; 3], BlockId> = BTreeMap::new();
    for bx in boxes {
        let Some(block) = shade_block(registry, bx.shade) else {
            continue;
        };
        let [x0, y0, z0] = [bx.min[0] as i32, bx.min[1] as i32, bx.min[2] as i32];
        let [x1, y1, z1] = [bx.max[0] as i32, bx.max[1] as i32, bx.max[2] as i32];
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let shell = x == x0 || x == x1 || y == y0 || y == y1 || z == z0 || z == z1;
                    if shell {
                        map.insert([x, y, z], block);
                    }
                }
            }
        }
    }
    map.into_iter()
        .map(|([x, y, z], id)| (BlockPos::new(x, y, z), id))
        .collect()
}

/// 持有 `"frontier"` 预设的远景 `Landmarks` 实例与轻量站点剪影缓存。
#[derive(Default)]
pub(crate) struct FrontierLandmarks {
    landmarks: Option<Landmarks>,
    last_key: Option<(i64, i64, i64, i64)>,
    silhouettes: BTreeMap<Name, Vec<CoarseBox>>,
}

impl FrontierLandmarks {
    pub(crate) fn withdraw(&mut self) -> Vec<mw_scene::voxel::SpaceId> {
        self.landmarks
            .as_mut()
            .map_or_else(Vec::new, Landmarks::withdraw)
    }

    pub(crate) fn reach(&self, eye: glam::Vec3, sight: f32) -> f32 {
        self.landmarks.as_ref().map_or(0.0, |l| l.reach(eye, sight))
    }

    fn refresh(&mut self, seed: i64, center: [i64; 2], radius: i64) {
        let key = (seed, center[0], center[1], radius);
        if let Some((ls, lx, lz, lr)) = self.last_key {
            let moved = (center[0] - lx).abs().max((center[1] - lz).abs());
            if ls == seed && moved < REFRESH_STEP && lr >= radius {
                return;
            }
        }
        self.last_key = Some(key);
        let terrain = LayeredTerrain::default();
        let climate = LatticeClimate::default();
        let ex = ExclusionSet::empty();
        let rect = [
            center[0] - radius,
            center[1] - radius,
            center[0] + radius,
            center[1] + radius,
        ];
        // 查询 Tier <= 2，仅保留 Tier 0（预留奇观）与 Tier 1B（高塔）。
        let sites = sites_in_rect(seed, &terrain, &climate, &ex, rect, 2);
        self.silhouettes.clear();
        for s in sites {
            if s.tier != 0 && s.tier != 2 {
                continue;
            }
            let pos = BlockPos::new(s.anchor[0] as i32, s.anchor[1] as i32, s.anchor[2] as i32);
            let name: Name = (site_label(s.tier, s.archetype), pos);
            self.silhouettes.insert(name, s.silhouette);
        }
    }
}

impl SpaceHost {
    pub(crate) fn frontier_reach(&self, eye: glam::Vec3) -> f32 {
        self.frontier.reach(eye, self.outlook.sight)
    }

    /// 仅在 `"frontier"` 预设下将附近 `Tier 1B`/`Tier 0` 剪影接入 `mw-landmark`。
    pub(crate) fn paint_frontier(
        &mut self,
        preset: &str,
        seed: i64,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        if preset != FRONTIER_PRESET {
            return;
        }
        let eye = self.outlook.eye;
        let sight = self.outlook.sight;
        let radius = (sight as i64).clamp(MIN_QUERY_RADIUS, MAX_QUERY_RADIUS);
        let center = [eye.x.floor() as i64, eye.z.floor() as i64];
        self.frontier.refresh(seed, center, radius);
        if self.frontier.landmarks.is_none() {
            let (Some(registry), Some(slots)) = (&self.registry, self.painter.slots()) else {
                return;
            };
            if self.frontier.silhouettes.is_empty() {
                return;
            }
            self.frontier.landmarks = Some(Landmarks::new(
                registry.clone(),
                slots.clone(),
                FRONTIER_FIRST_ID,
            ));
        }
        let Some(all) = &mut self.frontier.landmarks else {
            return;
        };
        let wanted: Vec<Name> = self.frontier.silhouettes.keys().copied().collect();
        let silhouettes = &self.frontier.silhouettes;
        all.follow(&wanted, |name| {
            let boxes = silhouettes.get(name).cloned().unwrap_or_default();
            move |registry: &Registry| silhouette_to_cells(&boxes, registry)
        });
        out.gone.extend(all.take_gone());
        let draws = all.frame(eye, sight, |c| streamer.draws(c));
        out.frames.extend(draws.into_iter().map(|d| SpaceFrame {
            id: d.id,
            place: d.place,
            cut: false,
            hidden: d.hidden,
            bend: None,
            meshes: d.meshes,
            removed: d.removed,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockDef;
    use mw_worldgen::Palette;

    fn test_registry() -> Registry {
        let mut reg = Registry::new();
        Palette::register(&mut reg).unwrap();
        for name in mw_sites::EXTRA_BLOCKS
            .iter()
            .copied()
            .chain(mw_sites::TOWER_EXTRA_BLOCKS.iter().copied())
        {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
        reg
    }

    #[test]
    fn converts_tower_silhouettes_to_bounded_cells() {
        let reg = test_registry();
        let terrain = LayeredTerrain::default();
        let climate = LatticeClimate::default();
        let ex = ExclusionSet::empty();
        let sites = sites_in_rect(2026, &terrain, &climate, &ex, [-1600, -1600, 1600, 1600], 2);
        let towers: Vec<_> = sites.into_iter().filter(|s| s.tier == 2).collect();
        assert!(!towers.is_empty(), "应能查询到至少一座 Tier 1B 高塔");
        for t in towers.iter().take(5) {
            let cells = silhouette_to_cells(&t.silhouette, &reg);
            assert!(!cells.is_empty(), "高塔剪影转换为 Cells 后不应为空");
            let [bmin, bmax] = t.bounds;
            for (p, id) in cells {
                assert!(i64::from(p.x) >= bmin[0] && i64::from(p.x) <= bmax[0]);
                assert!(i64::from(p.y) >= bmin[1] && i64::from(p.y) <= bmax[1]);
                assert!(i64::from(p.z) >= bmin[2] && i64::from(p.z) <= bmax[2]);
                assert_ne!(id, mw_world::AIR);
            }
        }
    }

    #[test]
    fn non_frontier_preset_does_not_initialize_landmarks() {
        let mut fl = FrontierLandmarks::default();
        fl.refresh(2026, [0, 0], 256);
        assert!(fl.landmarks.is_none());
        assert_eq!(fl.reach(glam::Vec3::ZERO, 512.0), 0.0);
        assert_eq!(site_label(2, 0), "frontier_tower_cantilever_beacon");
        assert_eq!(site_label(2, 4), "frontier_tower_chain_skywatch");
        assert_eq!(site_label(0, 0), "frontier_wonder");
    }
}
