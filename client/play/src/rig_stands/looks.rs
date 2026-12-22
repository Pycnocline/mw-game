//! 每帧挑出要画的机器，并答出每台此刻在转、停着还是故障。

use crate::game::VoxelGame;
use mw_scene::voxel::rig::{crowd::Stand, crowd::Viewpoint, Look};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use std::time::Instant;

/// 隔多少毫秒重新查一次样子和光照，近处和 [`FAR`] 格以外。
const LOOK_MS: [u64; 2] = [200, 1000];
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
        // 联机时没有本地模拟的钟，用真实时间；这里只决定画面。
        let now_ms = match self.dim.simulation.now_ms() {
            0 => rigs
                .opened
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis() as u64,
            ms => ms,
        };
        let mut out = rigs.stands(now_ms, every, |pos, lit_from| {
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
        self.dim.rigs = rigs;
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

    /// 在生产就转；产物堵住、等级不够、电压不对亮故障；其余停着等料。联机时本机没有机器状态，都画成停着。
    #[cfg(feature = "factory")]
    pub(super) fn machine_look(&self, pos: BlockPos) -> Look {
        use mw_machine::Diagnosis as D;
        use mw_power::{TermStatus as T, Wait};
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Look::Idle;
        };
        // 归厂房统一推进的设备只看厂房；它自己的机器状态那时一直是缺料。
        if factory.plant_device_running(pos) == Some(true) {
            return Look::Run;
        }
        match factory.industry.shop.diagnose(pos) {
            Some(D::Running) => Look::Run,
            Some(D::OutputBlocked(_) | D::FluidBlocked(_) | D::TierTooLow) => Look::Fault,
            Some(D::NoPower(Wait::Status(T::Overvoltage | T::TierTooLow | T::TierConflict))) => {
                Look::Fault
            }
            Some(_) => Look::Idle,
            None => match factory.industry.generator_status(pos) {
                Some(g) if g.output > 0 => Look::Run,
                Some(_) => Look::Idle,
                None => Look::Idle,
            },
        }
    }
}
