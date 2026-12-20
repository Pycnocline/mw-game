//! 物理域状态：两类待查队列、已走的步数与游戏毫秒时钟。

use crate::cells::{bp, Cells, PhysicsRead, Pos};
use crate::fall::{key_of, FallQueue};
use crate::fluid::FluidQueue;
use crate::{FALL_STEP_MS, FLUID_STEP_MS};
use mw_world::{BlockPos, CHUNK_SIZE};

/// 物理域状态。内存里的修订 `rev` 不入编码，读档后从 0 开始。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicsState {
    pub(crate) now_ms: u64,
    pub(crate) fluid_steps: u64,
    pub(crate) fall_steps: u64,
    pub(crate) fluid: FluidQueue,
    pub(crate) fall: FallQueue,
    pub(crate) rev: u64,
}

impl PhysicsState {
    /// 从游戏毫秒 0 起的空状态，用于新世界。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从游戏毫秒 `now_ms` 起的空状态：此前的时间视为已走完，不产生欠时。
    /// 用于旧档首次打开，避免把整个游戏史当成欠时去补算。
    pub fn at(now_ms: u64) -> Self {
        Self {
            now_ms,
            fluid_steps: now_ms / FLUID_STEP_MS,
            fall_steps: now_ms / FALL_STEP_MS,
            ..Self::default()
        }
    }

    /// 已收到的最晚游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// 已走过的流体步数。
    pub fn fluid_steps(&self) -> u64 {
        self.fluid_steps
    }

    /// 已走过的下落（含支撑）步数。
    pub fn fall_steps(&self) -> u64 {
        self.fall_steps
    }

    /// 流体欠时（毫秒），含不足一步的余量。
    pub fn owed_fluid_ms(&self) -> u64 {
        self.now_ms - self.fluid_steps * FLUID_STEP_MS
    }

    /// 下落与支撑欠时（毫秒），含不足一步的余量。
    pub fn owed_fall_ms(&self) -> u64 {
        self.now_ms - self.fall_steps * FALL_STEP_MS
    }

    /// 待更新的流体格数。
    pub fn pending_fluid(&self) -> usize {
        self.fluid.due.len()
    }

    /// 待查的重力方块格数。
    pub fn pending_gravity(&self) -> usize {
        self.fall.gravity.len()
    }

    /// 待查的支撑方块格数。
    pub fn pending_support(&self) -> usize {
        self.fall.support.len()
    }

    /// 内存修订：每次 [`crate::commit`] 加一。
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// 宿主改了某格（玩家挖放、地形提交）：本格和邻格排入待查。
    pub fn notify_changed(&mut self, view: &dyn PhysicsRead, pos: Pos) {
        self.observe(&Cells::new(view), &[bp(pos)]);
    }

    pub(crate) fn observe(&mut self, cells: &Cells, changed: &[BlockPos]) {
        for &p in changed {
            self.fluid.notify(cells, p, self.fluid_steps);
            self.fall.notice(p);
        }
    }

    /// 区块载入：把会变化的流体格排入待更新，静止的水体不排入。
    pub fn notify_chunk(&mut self, view: &dyn PhysicsRead, chunk: Pos) {
        self.fluid
            .notify_chunk(&Cells::new(view), chunk, self.fluid_steps);
    }

    /// 区块卸载：丢弃其中的待查项。
    pub fn forget_chunks(&mut self, chunks: &[Pos]) {
        let inside = |p: Pos| chunks.contains(&p.map(|c| c.div_euclid(CHUNK_SIZE)));
        self.fluid.due.retain(|(_, p)| !inside(*p));
        self.fall
            .gravity
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .support
            .retain(|k| !inside(crate::fall::pos_of(*k)));
    }

    /// 旧档首次打开：没有独立的物理存档，从已加载区块按坐标重建。
    /// 时钟从 `now_ms` 起；流体按区块载入规则排队，重力方块与需支撑方块逐格排队。
    pub fn rebuild_from_loaded(now_ms: u64, view: &dyn PhysicsRead, chunks: &[Pos]) -> Self {
        let mut state = Self::at(now_ms);
        let cells = Cells::new(view);
        let reg = view.registry();
        let mut sorted = chunks.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for chunk in sorted {
            state.fluid.notify_chunk(&cells, chunk, state.fluid_steps);
            let o = chunk.map(|c| c * CHUNK_SIZE);
            for i in 0..CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE {
                let p = [
                    o[0] + i % CHUNK_SIZE,
                    o[1] + i / CHUNK_SIZE / CHUNK_SIZE,
                    o[2] + i / CHUNK_SIZE % CHUNK_SIZE,
                ];
                let Some(def) = cells.block(bp(p)).and_then(|b| reg.def(b)) else {
                    continue;
                };
                if def.falling {
                    state.fall.gravity.insert(key_of(p));
                }
                if def.needs_support {
                    state.fall.support.insert(key_of(p));
                }
            }
        }
        state
    }
}
