//! 每帧挑出要画的机器，并答出每台此刻在转、停着还是故障。

use crate::game::VoxelGame;
#[cfg(feature = "factory")]
use mw_factory_host::Motion;
use mw_scene::voxel::rig::{crowd::Stand, crowd::Viewpoint, Look};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use std::time::Instant;

/// 隔多少毫秒重新查一次样子和光照，近处和 [`FAR`] 格以外。
const LOOK_MS: [u64; 2] = [super::LOOK_NEAR_MS, 1000];
/// 多远算远处。
const FAR: f32 = 64.;
/// 区块外还可能露出多少格：整机会伸到隔壁区块。
const REACH: f32 = mw_world::body::SPAN as f32;

impl VoxelGame {
    /// 已载入区块里全部有造型的机器。
    pub fn rig_stands(&mut self) -> Vec<Stand> {
        self.stands_where(|_| Some(LOOK_MS[0]))
    }

    /// 从 `view` 看得见的，和近得影子会落进画面的机器，画面用。
    pub fn rig_stands_seen(&mut self, view: &Viewpoint) -> Vec<Stand> {
        self.stands_where(|chunk| {
            let o = chunk.origin();
            let low = glam::Vec3::new(o.x as f32, o.y as f32, o.z as f32);
            let (low, high) = (low - REACH, low + CHUNK_SIZE as f32 + REACH);
            let away = view.eye.clamp(low, high).distance(view.eye);
            let seen = view.frustum.intersects_aabb(low.into(), high.into());
            (seen || away < FAR).then_some(LOOK_MS[usize::from(away > FAR)])
        })
    }

    fn stands_where(&mut self, every: impl Fn(ChunkPos) -> Option<u64>) -> Vec<Stand> {
        let mut rigs = std::mem::take(&mut self.dim.rigs);
        // 查样子时要读服务端答来的那份，先留在原处。
        #[cfg(feature = "factory")]
        std::mem::swap(&mut self.dim.rigs.told, &mut rigs.told);
        // 联机时没有本地模拟的钟，用真实时间；这里只决定画面。
        let now_ms = match self.dim.simulation.now_ms() {
            0 => rigs
                .opened
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis() as u64,
            ms => ms,
        };
        let seat = |pos: BlockPos, kind: &super::Kind| {
            let corner = pos.offset(kind.corner);
            let at = [corner.x, corner.y, corner.z].map(|v| v as f32);
            Some((at, glam::Quat::IDENTITY))
        };
        let mut out = rigs.stands(now_ms, every, seat, |pos, lit_from| {
            let level = |off: &[i32; 3]| {
                let p = pos.offset(*off);
                self.light_at(glam::IVec3::new(p.x, p.y, p.z))
            };
            let lit = lit_from.iter().filter_map(level);
            let light = lit.fold([0; 2], |[b, s]: [u8; 2], l| {
                [b.max(l.block * 17), s.max(l.sky * 17)]
            });
            (self.machine_look(pos), light)
        });
        #[cfg(feature = "factory")]
        std::mem::swap(&mut self.dim.rigs.told, &mut rigs.told);
        self.dim.rigs = rigs;
        out.extend(self.spectacle_stands(now_ms));
        out.extend(self.deck_stands(now_ms));
        #[cfg(feature = "factory")]
        out.extend(self.ship_stands(now_ms));
        // 指挥视角切开时，立在切面以上的整台不画。
        if let Some(top) = self.cutaway() {
            out.retain(|s| s.placed.at[1] <= top as f32);
        }
        out
    }

    #[cfg(not(feature = "factory"))]
    pub(super) fn machine_look(&self, _: BlockPos) -> Look {
        Look::Idle
    }

    /// 在生产就转；产物堵住、等级不够、电压不对亮故障；其余停着等料。联机时用服务端答来的。
    #[cfg(feature = "factory")]
    pub(super) fn machine_look(&self, pos: BlockPos) -> Look {
        let motion = match self.dim.simulation.state().factory.as_ref() {
            Some(factory) => factory.motion(pos),
            None => self.dim.rigs.told.motion(pos),
        };
        match motion {
            Motion::Idle => Look::Idle,
            Motion::Run => Look::Run,
            Motion::Fault => Look::Fault,
        }
    }
}
