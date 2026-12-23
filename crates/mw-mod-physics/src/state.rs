//! 物理域状态：两类待查队列、已走的步数与游戏毫秒时钟。

use crate::cells::{bp, Cells, PhysicsRead, Pos};
use crate::fall::{key_of, FallMode, FallQueue};
use crate::flood::Flood;
use crate::fluid::FluidQueue;
use crate::leaves::LeafQueue;
use crate::{FALL_STEP_MS, FLUID_STEP_MS};
use mw_world::{coord, BlockPos, Coord, CHUNK_SIZE};

/// 物理域状态。内存里的修订 `rev` 不入编码，读档后从 0 开始。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicsState {
    pub(crate) now_ms: u64,
    pub(crate) fluid_steps: u64,
    pub(crate) fall_steps: u64,
    pub(crate) fluid: FluidQueue,
    pub(crate) fall: FallQueue,
    pub(crate) flood: Flood,
    pub(crate) leaves: LeafQueue,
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

    /// 宿主把冻结的那段时间整体跳过：时钟与步数抬到 `now_ms`，不产生欠时，队列原样保留。
    /// 用于维度停放期间物理不推进、恢复活动时从当下接着走；已不早于该时刻则什么都不做。
    pub fn skip_to(&mut self, now_ms: u64) {
        if now_ms <= self.now_ms {
            return;
        }
        self.now_ms = now_ms;
        self.fluid_steps = self.fluid_steps.max(now_ms / FLUID_STEP_MS);
        self.fall_steps = self.fall_steps.max(now_ms / FALL_STEP_MS);
    }

    /// 放弃欠下的步数，从当下接着走，队列原样保留。
    /// 用于载入存档：欠时只该抹平几帧卡顿，带进新的一局会让流体和下落长时间加速。
    pub fn drop_backlog(&mut self) {
        self.fluid_steps = self.fluid_steps.max(self.now_ms / FLUID_STEP_MS);
        self.fall_steps = self.fall_steps.max(self.now_ms / FALL_STEP_MS);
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

    /// 待灌水的格数。
    pub fn pending_flood(&self) -> usize {
        self.flood.len()
    }

    /// 爆炸炸掉了 `removed` 这些格子（已写进 `view`）：挨着大水体的缺口在停手后灌满到水面。
    ///
    /// 只认取之不尽且成片的水体，桶里倒出的小水池不算。水面高于 `ceiling`（海平面）
    /// 的高处湖泊只灌到 `ceiling`，免得顺着山坡一直漫下去。灌水从低处往高处，每步限量。
    pub fn flood_after_blast(&mut self, view: &dyn PhysicsRead, removed: &[Pos], ceiling: Coord) {
        self.flood
            .seed(&Cells::new(view), removed, ceiling, self.fluid_steps);
    }

    /// 设置重力方块下落模式。此设置不写入存档，由宿主每次启动时设置。
    ///
    /// 从 [`FallMode::Bodies`] 切回 [`FallMode::Grid`] 时，会把已移交但尚未离场的格子
    /// 重新排回重力待查队列并清空兜底标记。
    pub fn set_fall_mode(&mut self, mode: FallMode) {
        if self.fall.mode == FallMode::Bodies && mode == FallMode::Grid {
            self.fall
                .gravity
                .extend(std::mem::take(&mut self.fall.handed));
            self.fall.grid_only.clear();
        }
        self.fall.mode = mode;
    }

    /// 当前重力方块下落模式（默认 [`FallMode::Grid`]）。
    pub fn fall_mode(&self) -> FallMode {
        self.fall.mode
    }

    /// 将这些位置的重力方块改为逐格下落兜底（宿主刚体交接失败时调用）。
    ///
    /// 会从已移交集合移除并重新排入重力待查队列，后续按 [`FallMode::Grid`] 规则逐格下落，
    /// 落地或碎裂前不会再重复上报到 [`crate::Proposed::loose`]。
    pub fn fall_in_grid(&mut self, positions: &[Pos]) {
        for &p in positions {
            let k = key_of(p);
            self.fall.handed.remove(&k);
            self.fall.grid_only.insert(k);
            self.fall.gravity.insert(k);
        }
    }

    /// 待查的重力方块格数。
    pub fn pending_gravity(&self) -> usize {
        self.fall.gravity.len()
    }

    /// 待查的支撑方块格数。
    pub fn pending_support(&self) -> usize {
        self.fall.support.len()
    }

    /// 待复查或待枯萎的树叶格数。
    pub fn pending_leaves(&self) -> usize {
        self.leaves.len()
    }

    /// 内存修订：每次 [`crate::commit`] 加一。
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// 宿主改了某格（玩家挖放、地形提交）：本格和邻格排入待查。
    pub fn notify_changed(&mut self, view: &dyn PhysicsRead, pos: Pos) {
        self.observe(&Cells::new(view), &[bp(pos)]);
    }

    /// 宿主一次改了许多格：排队结果与逐格调用 [`Self::notify_changed`] 相同，
    /// 前提是这些格子都已写进 `view`。成片挖掘和爆炸走这里。
    pub fn notify_changed_many(&mut self, view: &dyn PhysicsRead, positions: &[Pos]) {
        let changed: Vec<BlockPos> = positions.iter().map(|&p| bp(p)).collect();
        self.observe(&Cells::new(view), &changed);
    }

    /// 区块载入：把会变化的流体格排入待更新，静止的水体不排入。
    pub fn notify_chunk(&mut self, view: &dyn PhysicsRead, chunk: Pos) {
        self.fluid
            .notify_chunk(&Cells::new(view), chunk, self.fluid_steps);
    }

    /// 区块卸载：丢弃其中的待查项。
    pub fn forget_chunks(&mut self, chunks: &[Pos]) {
        let inside = |p: Pos| chunks.contains(&p.map(|c| c.div_euclid(coord(CHUNK_SIZE))));
        self.fluid.due.retain(|(_, p)| !inside(*p));
        self.flood.retain(|p| !inside(p));
        self.fall
            .gravity
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .support
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .handed
            .retain(|k| !inside(crate::fall::pos_of(*k)));
        self.fall
            .grid_only
            .retain(|k| !inside(crate::fall::pos_of(*k)));
    }

    /// 旧档首次打开：没有独立的物理存档，从已加载区块按坐标重建。
    /// 时钟从 `now_ms` 起；流体按区块载入规则排队，重力方块与需支撑方块逐格排队。
    pub fn rebuild_from_loaded(now_ms: u64, view: &dyn PhysicsRead, chunks: &[Pos]) -> Self {
        let mut state = Self::at(now_ms);
        state.adopt_chunks(view, chunks);
        state
    }

    /// 把这些区块里的待查项按坐标并入队列：流体同区块载入，重力方块与需支撑方块逐格排队。
    /// 旧档首次打开的会话里，区块是陆续载入的，宿主每载入一块就并入一块；
    /// 一次传入多块与逐块传入的结果相同。
    pub fn adopt_chunks(&mut self, view: &dyn PhysicsRead, chunks: &[Pos]) {
        let cells = Cells::new(view);
        let reg = view.registry();
        let mut sorted = chunks.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for chunk in sorted {
            self.fluid.notify_chunk(&cells, chunk, self.fluid_steps);
            let wanted = |b| reg.def(b).is_some_and(|d| d.falling || d.needs_support);
            if !cells.chunk_may_have(chunk, wanted) {
                continue;
            }
            let o = chunk.map(|c| c * coord(CHUNK_SIZE));
            cells.each_block(chunk, &mut |i, b| {
                let Some(def) = reg.def(b).filter(|d| d.falling || d.needs_support) else {
                    return;
                };
                let i = i as i32;
                let key = key_of([
                    o[0] + coord(i % CHUNK_SIZE),
                    o[1] + coord(i / CHUNK_SIZE / CHUNK_SIZE),
                    o[2] + coord(i / CHUNK_SIZE % CHUNK_SIZE),
                ]);
                if def.falling {
                    self.fall.gravity.insert(key);
                }
                if def.needs_support {
                    self.fall.support.insert(key);
                }
            });
        }
    }
}
