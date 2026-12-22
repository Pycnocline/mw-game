//! 玩家的眼睛和载具：看着哪辆的哪一格，离得多远。
use super::SpaceHost;
use glam::Vec3;
use mw_player::{raycast, Hit, WorldView};
use mw_space_store::SpaceKey;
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

impl SpaceHost {
    /// 从 `eye` 看出去最先碰到哪辆载具的哪一格，以及多远。
    pub(super) fn aim(&self, registry: &Registry, eye: Vec3, way: Vec3, reach: f32) -> Option<Aim> {
        let yard = self.yard.as_ref()?;
        let near = yard.fleet.keys().filter_map(|key| {
            let pose = yard.fleet.shown(key)?;
            let space = self.spaces.get(key)?;
            let from = Vec3::from(pose.point_in(eye.as_dvec3().to_array()).map(|v| v as f32));
            let to = pose.turn.inverse().apply(way.as_dvec3().to_array());
            let to = Vec3::from(to.map(|v| v as f32));
            let hit = raycast(&WorldView::new(space, registry), from, to, reach)?;
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            Some(Aim {
                key,
                at,
                hit,
                eye: from,
                way: to,
            })
        });
        near.min_by(|a, b| a.hit.distance.total_cmp(&b.hit.distance))
    }

    /// 眼睛在每辆载具格子里的什么位置，减去眼高，核对触达距离用。
    pub(crate) fn decks(&self, eye: Vec3) -> Vec<(SpaceKey, [f64; 3])> {
        let up = f64::from(mw_player::PlayerConfig::default().eye_height);
        let fleet = self.yard.as_ref().map(|y| &y.fleet);
        let near = fleet.into_iter().flat_map(|f| {
            f.keys().filter_map(|key| {
                let [x, y, z] = f.shown(key)?.point_in(eye.as_dvec3().to_array());
                Some((key, [x, y - up, z]))
            })
        });
        near.collect()
    }
}
