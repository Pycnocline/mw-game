//! 载具和大环上有造型的机器摆在世界里的哪一点、多亮。造型的登记和动作见 `rig_stands`。
use super::SpaceHost;
use glam::{DQuat, DVec3, Quat};
use mw_space::Placed;
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeMap;

/// 一个空间此刻的摆放。
pub(crate) struct Deck(Placed);

impl Deck {
    /// 占地的角在 `corner`、占 `span` 格的机器：角落在世界哪一点，整台怎么转。
    ///
    /// 环面是弯的，机器不弯，按占地正中贴着地面。
    pub fn seat(&self, corner: BlockPos, span: [u32; 2]) -> Option<([f32; 3], Quat)> {
        let half = DVec3::new(f64::from(span[0]) / 2.0, 0.0, f64::from(span[1]) / 2.0);
        let mid = DVec3::from([corner.x, corner.y, corner.z].map(f64::from)) + half;
        let turn = DQuat::from_array(self.0.turn_at(mid.to_array()).0).normalize();
        let at = DVec3::from(self.0.point_out(mid.to_array())) - turn * half;
        at.is_finite()
            .then(|| (at.as_vec3().to_array(), turn.as_quat()))
    }
}

impl SpaceHost {
    pub(crate) fn has(&self, key: SpaceKey) -> bool {
        self.spaces.get(key).is_some()
    }

    pub(crate) fn space(&self, key: SpaceKey) -> Option<&Space> {
        self.spaces.get(key)
    }

    /// 取走方块变过、要重数机器的区块。
    pub(crate) fn take_restaged(&mut self) -> Vec<(SpaceKey, ChunkPos)> {
        std::mem::take(&mut self.restaged).into_iter().collect()
    }

    /// 全部空间此刻的摆放，和这一帧的画面同一时刻。
    pub(crate) fn seats(&self) -> BTreeMap<SpaceKey, Deck> {
        let all = self.nearby(self.now_ms).into_iter();
        all.map(|n| (n.key, Deck(n.placed))).collect()
    }

    /// 一格有多亮，0..=255：方块光、天光。载具整辆一样亮。
    pub(crate) fn lit(&self, key: SpaceKey, at: BlockPos) -> [u8; 2] {
        if !self.rings.contains_key(&key) {
            return self.light_of(key);
        }
        let light = self.cell_light(key, at);
        light.map_or([0, 255], |l| [l.block * 17, l.sky * 17])
    }
}
