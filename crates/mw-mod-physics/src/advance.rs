//! 固定步长推进与卡顿补算：整数游戏毫秒，严格按到期时刻先后。

use crate::cells::{Cells, PhysicsRead, Pos};
use crate::{
    PhysicsState, FALL_STEP_MS, FLUID_BUDGET, FLUID_STEP_MS, GRAVITY_BUDGET, MAX_FALL_STEPS,
    MAX_FLUID_STEPS, SUPPORT_BUDGET,
};
use mw_world::BlockId;
use std::collections::BTreeSet;

/// 一次推进给地形域的拟议。物理自己不写格子。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proposed {
    /// 绝对写入“位置 := 方块”，按位置升序，已去掉与视图相同的项。
    pub sets: Vec<(Pos, BlockId)>,
    /// 因失去支撑碎掉或掉落的方块，原位置已在 `sets` 里写成空气。
    /// 宿主据此给出物品和门的另一半处理，物理不认识物品。
    pub broke: Vec<(Pos, BlockId)>,
    /// 失去原木支撑后自然枯萎的树叶，原位置已在 `sets` 里写成空气。
    /// 与 `broke` 分开，宿主只按坐标结算树苗概率掉落，不掉树叶本体。
    pub decayed: Vec<(Pos, BlockId)>,
    /// [`crate::FallMode::Bodies`] 模式下检测到整簇悬空的重力方块连通簇。
    /// 物理不修改这些格子，由宿主交给刚体物理；失败时调 [`PhysicsState::fall_in_grid`]。
    pub loose: Vec<Vec<(Pos, BlockId)>>,
    /// 建议再次调用 [`PhysicsState::advance`] 的游戏毫秒，升序去重。
    /// 还有欠时时是当前时刻（立即再来一轮），否则是队列非空的各类步的下次到期时刻。
    pub wakes: Vec<u64>,
}

/// 一类步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Fluid,
    Fall,
}

/// 已走 `fs` 个流体步、`gs` 个下落步、现时 `now` 毫秒时，下一步是哪一类。
/// 取到期最早的；同刻先流体；都没到期返回 `None`。
pub(crate) fn next_step(fs: u64, gs: u64, now: u64) -> Option<Step> {
    let f_due = (fs + 1).saturating_mul(FLUID_STEP_MS);
    let g_due = (gs + 1).saturating_mul(FALL_STEP_MS);
    match (f_due <= now, g_due <= now) {
        (true, true) => Some(if f_due <= g_due {
            Step::Fluid
        } else {
            Step::Fall
        }),
        (true, false) => Some(Step::Fluid),
        (false, true) => Some(Step::Fall),
        (false, false) => None,
    }
}

impl PhysicsState {
    /// 推进到游戏毫秒 `until_ms`（不会回退），返回拟议的格子变化。
    ///
    /// 流体每 50 ms 一步，下落与支撑每 60 ms 一步。步骤按到期时刻排序，同刻流体在前；
    /// 一次调用至多 4 个流体步和 3 个下落步。排在最前的一类步数用尽即结束本轮，
    /// 其后的步不得越过它，欠时和队列留给下一轮。同样的输入无论怎样分段，追到同一时刻结果一致。
    pub fn advance(&mut self, view: &dyn PhysicsRead, until_ms: u64) -> Proposed {
        self.advance_in(view, until_ms, None)
    }

    /// 仅结算位于 `active_chunks`（为 `None` 时结算全部）内的待查项；
    /// 范围外已加载区块的待查项留在原队列中不丢弃，重新进入后继续推进。
    pub fn advance_in(
        &mut self,
        view: &dyn PhysicsRead,
        until_ms: u64,
        active_chunks: Option<&BTreeSet<Pos>>,
    ) -> Proposed {
        let mut cells = Cells::new(view);
        let mut broke = Vec::new();
        let mut decayed = Vec::new();
        let mut loose = Vec::new();
        self.run_in(
            &mut cells,
            until_ms,
            active_chunks,
            &mut broke,
            &mut decayed,
            &mut loose,
        );
        self.proposed(cells, broke, decayed, loose)
    }

    /// 在已叠加暂存格子的 `cells` 上推进，领域的 `apply` 也走这里。
    pub(crate) fn run(
        &mut self,
        cells: &mut Cells,
        until_ms: u64,
        broke: &mut Vec<(Pos, BlockId)>,
        decayed: &mut Vec<(Pos, BlockId)>,
        loose: &mut Vec<Vec<(Pos, BlockId)>>,
    ) {
        self.run_in(cells, until_ms, None, broke, decayed, loose);
    }

    pub(crate) fn run_in(
        &mut self,
        cells: &mut Cells,
        until_ms: u64,
        active_chunks: Option<&BTreeSet<Pos>>,
        broke: &mut Vec<(Pos, BlockId)>,
        decayed: &mut Vec<(Pos, BlockId)>,
        loose: &mut Vec<Vec<(Pos, BlockId)>>,
    ) {
        self.now_ms = self.now_ms.max(until_ms);
        let (mut nf, mut ng) = (0, 0);
        while let Some(kind) = next_step(self.fluid_steps, self.fall_steps, self.now_ms) {
            if kind == Step::Fluid {
                if nf >= MAX_FLUID_STEPS {
                    break;
                }
                nf += 1;
                self.fluid_steps += 1;
                let changed =
                    self.fluid
                        .step_in(cells, self.fluid_steps, FLUID_BUDGET, active_chunks);
                self.observe(cells, &changed);
                // 灌进去的是源，本身不必再查；只有碰到别类流体的格子交给流动规则。
                for p in self.flood.step_in(cells, self.fluid_steps, active_chunks) {
                    self.fluid.notify(cells, p, self.fluid_steps);
                }
            } else {
                if ng >= MAX_FALL_STEPS {
                    break;
                }
                ng += 1;
                self.fall_steps += 1;
                let out = self
                    .fall
                    .step_in(cells, GRAVITY_BUDGET, SUPPORT_BUDGET, active_chunks);
                broke.extend(out.broke);
                loose.extend(out.loose);
                let (leaf_changed, leaf_decayed) =
                    self.leaves
                        .step_in(cells, self.fall_steps, crate::LEAF_BUDGET, active_chunks);
                decayed.extend(leaf_decayed);
                self.observe(cells, &out.changed);
                self.observe(cells, &leaf_changed);
            }
        }
    }

    pub(crate) fn proposed(
        &self,
        cells: Cells,
        broke: Vec<(Pos, BlockId)>,
        decayed: Vec<(Pos, BlockId)>,
        loose: Vec<Vec<(Pos, BlockId)>>,
    ) -> Proposed {
        Proposed {
            sets: cells.into_sets(),
            broke,
            decayed,
            loose,
            wakes: self.wakes(),
        }
    }

    fn wakes(&self) -> Vec<u64> {
        let f_due = (self.fluid_steps + 1).saturating_mul(FLUID_STEP_MS);
        let g_due = (self.fall_steps + 1).saturating_mul(FALL_STEP_MS);
        let mut out = Vec::new();
        if f_due <= self.now_ms || g_due <= self.now_ms {
            out.push(self.now_ms);
        }
        if let Some(&(t, _)) = self.fluid.due.first() {
            out.push(t.max(self.fluid_steps + 1).saturating_mul(FLUID_STEP_MS));
        }
        if let Some(t) = self.flood.due() {
            out.push(t.max(self.fluid_steps + 1).saturating_mul(FLUID_STEP_MS));
        }
        if !self.fall.gravity.is_empty() || !self.fall.support.is_empty() {
            out.push(g_due);
        }
        if let Some(t) = self.leaves.due() {
            out.push(t.max(self.fall_steps + 1).saturating_mul(FALL_STEP_MS));
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}
