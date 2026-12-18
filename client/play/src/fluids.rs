//! 流体接入游戏循环：水和熔岩的流动，规则见 `mw_world::fluid_sim`。
//!
//! 游戏刻固定每秒 [`TICKS_PER_SECOND`] 次，每次最多更新 [`BUDGET`] 个格子。
//! 方块一变（挖开、放置、重力方块落下），本格和邻格就排入待更新；
//! 新载入的区块里会变化的格子也排入（静止的海面不排入），所以海边的水会按规则流进新露出的缺口。

use crate::game::VoxelGame;
use mw_world::{FluidSim, WorldEvent};

const TICKS_PER_SECOND: f32 = 20.0;
/// 一刻最多更新的格子数，超出的留到下一刻。
const BUDGET: usize = 256;
/// 一帧最多补几刻，卡顿后不会一帧里算太多。
const MAX_TICKS: u32 = 4;

#[derive(Default)]
pub(crate) struct Fluids {
    sim: FluidSim,
    now: u64,
    clock: f32,
}

impl VoxelGame {
    /// 吸收这一帧的世界事件并推进流体。
    pub(crate) fn flow(&mut self, events: &[WorldEvent], dt: f32) {
        let f = &mut self.fluids;
        let world = self.streamer.world();
        f.sim.process_events(world, &*self.registry, events, f.now);
        for e in events {
            if let WorldEvent::ChunkLoaded(c) = e {
                f.sim.notify_chunk(world, &*self.registry, *c, f.now);
            }
        }
        f.clock += dt;
        let mut ticks = 0;
        while f.clock >= 1.0 / TICKS_PER_SECOND && ticks < MAX_TICKS {
            f.clock -= 1.0 / TICKS_PER_SECOND;
            ticks += 1;
            f.now += 1;
            f.sim
                .step(self.streamer.world_mut(), &*self.registry, f.now, BUDGET);
        }
        f.clock = f.clock.min(1.0 / TICKS_PER_SECOND);
    }
}
