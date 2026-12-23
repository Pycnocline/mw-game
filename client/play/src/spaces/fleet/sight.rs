//! 玩家的眼睛和载具：看着哪辆的哪一格，离得多远。
use super::SpaceHost;
use glam::{DVec3, Vec3};
use mw_player::{raycast, Hit, WorldView};
use mw_space::Grid;
use mw_space_store::SpaceKey;
use mw_space_walk::ring_shape_of;
use mw_world::{BlockPos, Registry};

/// 视线碰到的载具。
#[derive(Clone, Copy)]
pub(super) struct Aim {
    pub key: SpaceKey,
    pub at: BlockPos,
    /// 同一格和被点的面，坐标是载具的。
    pub hit: Hit,
    /// 眼睛和视线，坐标是载具的。
    pub eye: Vec3,
    pub way: Vec3,
}

/// 玩家在一个附着空间的格子里的脚底位置；站在外面时按眼睛换算，已减去眼高。
#[derive(Clone, Copy)]
pub(crate) struct DeckFeet {
    pub key: SpaceKey,
    pub feet: [f64; 3],
    grid: Grid,
}

impl DeckFeet {
    /// 同一位置离 `cell` 最近的写法。大环绕一圈回到原处，直接相减会差出整圈。
    pub fn near(&self, cell: BlockPos) -> [f64; 3] {
        let mid = [cell.x, cell.y, cell.z].map(|v| f64::from(v) + 0.5);
        self.grid.near(self.feet, mid)
    }
}

impl SpaceHost {
    /// 从 `eye` 看出去最先碰到哪辆载具的哪一格，以及多远。
    pub(super) fn aim(
        &self,
        registry: &Registry,
        eye: DVec3,
        way: Vec3,
        reach: f32,
    ) -> Option<Aim> {
        let yard = self.yard.as_ref()?;
        let near = yard.fleet.keys().filter_map(|key| {
            let pose = yard.fleet.shown(key)?;
            let space = self.spaces.get(key)?;
            let from = DVec3::from(pose.point_in(eye.to_array()));
            let to = pose.turn.inverse().apply(way.as_dvec3().to_array());
            let to = Vec3::from(to.map(|v| v as f32));
            let hit = raycast(&WorldView::new(space, registry), from, to, reach)?;
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            Some(Aim {
                key,
                at,
                hit,
                eye: from.as_vec3(),
                way: to,
            })
        });
        near.min_by(|a, b| a.hit.distance.total_cmp(&b.hit.distance))
    }

    /// 玩家在每辆载具和脚下大环的格子里的什么位置，核对触达距离用。
    pub(crate) fn decks(&self, eye: DVec3) -> Vec<DeckFeet> {
        let up = f64::from(mw_player::PlayerConfig::default().eye_height);
        let fleet = self.yard.as_ref().map(|y| &y.fleet);
        let near = fleet.into_iter().flat_map(|f| {
            f.keys().filter_map(|key| {
                let [x, y, z] = f.shown(key)?.point_in(eye.to_array());
                Some(DeckFeet {
                    key,
                    feet: [x, y - up, z],
                    grid: Grid::Straight,
                })
            })
        });
        let ring = self.rider.current().filter(|k| self.rings.contains_key(k));
        let ring = ring.zip(self.stash).and_then(|(key, stash)| {
            let shape = ring_shape_of(self.spaces.get(key)?);
            Some(DeckFeet {
                key,
                feet: stash.inner.pos.to_array(),
                grid: Grid::Ring(shape),
            })
        });
        near.chain(ring).collect()
    }
}
