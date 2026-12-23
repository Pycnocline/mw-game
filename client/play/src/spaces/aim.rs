//! 玩家在附着空间里瞄准的那一格：线框和裂纹按格子坐标画，再由这里摆到世界里。
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{DQuat, Quat, Vec3};
use mw_player::{FrameOutput, MiningEvent};
use mw_space::Placed;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, AIR};

/// 这一帧瞄准了哪个空间的哪一格。
#[derive(Clone, Copy)]
pub(super) struct Target {
    key: SpaceKey,
    cell: [i32; 3],
    distance: f32,
    crack: Option<f32>,
}

/// 附着空间里被瞄准的一格。
pub struct SpaceAim {
    /// 格子坐标。
    pub cell: [i32; 3],
    /// 格内线框的盒子组，含义同 [`VoxelGame::outline_groups`]。
    pub groups: Vec<Vec<([f32; 3], [f32; 3])>>,
    /// 挖到几成，没在挖为 `None`。
    pub crack: Option<f32>,
    placed: Placed,
}

impl SpaceAim {
    /// 把格子坐标里的一个小盒子摆到世界里：中心、尺寸和转向。
    pub fn put(&self, center: [f32; 3], size: [f32; 3]) -> (Vec3, Vec3, Quat) {
        let at = center.map(f64::from);
        // 弯过的格子越往外越宽，盒子跟着拉长。
        let squeeze = self.placed.grid.pace(at, [1.0; 3]);
        let size = std::array::from_fn(|i| size[i] / squeeze[i] as f32);
        let turn = DQuat::from_array(self.placed.turn_at(at).0).normalize();
        let out = self.placed.point_out(at).map(|v| v as f32);
        (out.into(), Vec3::from_array(size), turn.as_quat())
    }
}

impl SpaceHost {
    /// 记下玩家在空间 `key` 里瞄准了什么，坐标是格子的。
    pub(super) fn note_aim(&mut self, key: SpaceKey, out: &FrameOutput) {
        self.target = out.target.map(|hit| Target {
            key,
            cell: hit.cell.to_array(),
            distance: hit.distance,
            crack: match out.mining {
                MiningEvent::Progress { fraction, .. } => Some(fraction),
                _ => None,
            },
        });
        if let MiningEvent::Progress { cell, .. } = out.mining {
            self.note_dig(key, BlockPos::new(cell.x, cell.y, cell.z));
        }
    }
}

impl VoxelGame {
    /// 瞄准着的附着空间方块和它离眼睛多远。
    pub(crate) fn aimed_space_block(&self) -> Option<(mw_world::BlockId, f32)> {
        let host = &self.dim.spaces;
        let Target {
            key,
            cell,
            distance,
            ..
        } = host.target?;
        let block = host
            .spaces
            .get(key)?
            .get(BlockPos::new(cell[0], cell[1], cell[2]));
        (block != AIR).then_some((block, distance))
    }

    /// 玩家站在附着空间上时瞄准的那一格。主世界里的目标在每帧结果的 `target` 里。
    pub fn space_aim(&self) -> Option<SpaceAim> {
        let host = &self.dim.spaces;
        let Target {
            key, cell, crack, ..
        } = host.target?;
        let space = host.spaces.get(key)?;
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        // 刚挖掉的一格不再画框。
        if space.get(at) == AIR {
            return None;
        }
        let nearby = host.nearby(host.now_ms);
        let placed = nearby.iter().find(|n| n.key == key)?.placed;
        let groups = crate::camera_view::groups(space, &self.registry, at);
        Some(SpaceAim {
            cell,
            groups,
            crack,
            placed,
        })
    }
}
