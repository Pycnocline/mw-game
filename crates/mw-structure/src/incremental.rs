//! 大型结构按格跟踪：每个朝向记着哪些格子还不对，之后只核对变过的格子和区块。
//!
//! 结果与 [`crate::check`] 整座重查一致（`tests/incremental.rs` 逐步对照），代价只跟着变化量走。
//! 伸缩蓝图和小结构仍整座重查。
//!
//! 前提和整座重查的省事之处不同：世界的每处变化都要告诉跟踪器，方块改动走
//! `on_events`，区块进出走 `on_chunks_loaded`、`on_chunk_unloaded` 或 `defer_chunk`。

use crate::blueprint::{Blueprint, Facing, Slot};
use crate::check::{accepts, at, formed_at, Check, Issue, Report, MAX_ISSUES};
use crate::event::StructureEvent;
use crate::layout::Layout;
use crate::memory::Remembered;
use crate::plan::PlanCell;
use crate::tracker::Structures;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, AIR};
use std::collections::BTreeSet;

/// 蓝图格数达到这个数就按格跟踪。与报告上限同一个数：更小的蓝图，报告从不截断。
pub(crate) const LARGE: usize = MAX_ISSUES;

/// 一格的结果：0 表示对了，1 表示区块没载入，其余是 `2 + 那里的方块`。
type Mark = u32;
const OK: Mark = 0;
const AWAY: Mark = 1;

fn mark(slot_ok: bool, found: Option<BlockId>) -> Mark {
    match found {
        _ if slot_ok => OK,
        None => AWAY,
        Some(b) => b.0 + 2,
    }
}

fn found(mark: Mark) -> Option<BlockId> {
    mark.checked_sub(2).map(BlockId)
}

fn allowed(slot: &Slot) -> (&[BlockId], bool) {
    let (Slot::Shell {
        allowed, optional, ..
    }
    | Slot::Port {
        allowed, optional, ..
    }) = slot;
    (allowed, *optional)
}

/// 一座大结构的逐格结果，以及下次要核对的地方。
#[derive(Default)]
pub(crate) struct Grid {
    /// 按朝向排；空表示还没整座看过。
    marks: [Vec<Mark>; 4],
    wrong: [usize; 4],
    cells: BTreeSet<BlockPos>,
    chunks: BTreeSet<ChunkPos>,
    /// `last` 里的成形结果是按这张表得出的。
    built: bool,
}

impl Grid {
    fn set(&mut self, facing: usize, i: usize, new: Mark) {
        let old = std::mem::replace(&mut self.marks[facing][i], new);
        self.wrong[facing] = self.wrong[facing] + usize::from(new != OK) - usize::from(old != OK);
    }

    /// 未成形清单，与整座重查时的清单同一形状。
    pub(crate) fn plan(&self, bp: &Blueprint, origin: BlockPos, report: &Report) -> Vec<PlanCell> {
        let facing = report.facing;
        let marks = &self.marks[facing as usize];
        let own = report.issues.binary_search_by_key(&origin, |i| i.pos);
        let own = own.ok().map_or(OK, |n| mark(false, report.issues[n].found));
        let controller = (origin, bp.controllers.as_slice(), own);
        let cells = bp.cells.iter().zip(marks).filter_map(|(c, &m)| {
            let (allowed, optional) = allowed(&c.slot);
            (!optional).then(|| (at(origin, facing, c.at), allowed, m))
        });
        std::iter::once(controller)
            .chain(cells)
            .map(|(pos, expected, m)| PlanCell {
                pos,
                expected: expected.to_vec(),
                found: found(m),
                ok: m == OK,
            })
            .collect()
    }
}

/// 核对完一座大结构后要做的事。
enum Outcome {
    Same,
    New(Check),
}

impl Outcome {
    fn of(now: Check, last: &Check) -> Outcome {
        if *last == now {
            Outcome::Same
        } else {
            Outcome::New(now)
        }
    }
}

/// 核对 `grid` 里记下的地方，返回结果。`seen` 跟着更新。
fn refresh(
    bp: &Blueprint,
    layout: &Layout,
    origin: BlockPos,
    world: &dyn BlockAccess,
    grid: &mut Grid,
    last: &Check,
    seen: &mut Vec<BlockId>,
) -> Outcome {
    let cells = std::mem::take(&mut grid.cells);
    let chunks = std::mem::take(&mut grid.chunks);
    let was = match last {
        Check::Formed(f) if grid.built => Some(f.facing),
        _ => None,
    };
    // 成形后某个可空格换了方块，组成结构的格子和口可能跟着变。
    let mut reshaped = false;
    for (n, facing) in Facing::ALL.into_iter().enumerate() {
        let fresh = grid.marks[n].is_empty();
        let dirty: Vec<usize> = if fresh {
            grid.marks[n] = vec![OK; layout.offsets.len()];
            (0..layout.offsets.len()).collect()
        } else {
            let from_chunks = chunks
                .iter()
                .flat_map(|&c| layout.within(origin, facing, c));
            let from_cells = cells
                .iter()
                .flat_map(|&p| layout.indices(origin, facing, p));
            from_chunks.chain(from_cells).collect()
        };
        for i in dirty {
            let slot = &bp.cells[i].slot;
            let block = world.block(at(origin, facing, layout.offsets[i]));
            grid.set(n, i, mark(accepts(slot, block), block));
            if was == Some(facing) {
                if let (Some(b), Some(old)) = (block, seen.get_mut(i + 1)) {
                    reshaped |= *old != b && allowed(slot).1;
                    *old = b;
                }
            }
        }
    }
    let here = world.block(origin);
    // 控制器不在格子表里；换了外观变体也要记下。
    if let (Some(_), Some(b), Some(old)) = (was, here, seen.first_mut()) {
        *old = b;
    }
    let no_controller = !here.is_some_and(|b| bp.controllers.contains(&b));
    let count = |n: usize| grid.wrong[n] + usize::from(no_controller);
    if let Some(n) = (0..4).find(|&n| count(n) == 0) {
        let facing = Facing::ALL[n];
        if was == Some(facing) && !reshaped {
            return Outcome::Same;
        }
        grid.built = true;
        seen.clear();
        seen.extend(here);
        // 一格一项，下标要和蓝图对齐。
        seen.extend(
            layout
                .offsets
                .iter()
                .map(|&o| world.block(at(origin, facing, o)).unwrap_or(AIR)),
        );
        return Outcome::of(Check::Formed(formed_at(bp, origin, facing, world)), last);
    }
    grid.built = false;
    seen.clear();
    // 错得最少的朝向；一样多取靠前的。
    let n = (1..4).fold(0, |best, n| if count(n) < count(best) { n } else { best });
    let facing = Facing::ALL[n];
    let controller = no_controller.then(|| Issue {
        pos: origin,
        expected: bp.controllers.clone(),
        found: here,
    });
    let wrong = grid.marks[n]
        .iter()
        .enumerate()
        .filter(|(_, &m)| m != OK)
        .map(|(i, &m)| Issue {
            pos: at(origin, facing, layout.offsets[i]),
            expected: allowed(&bp.cells[i].slot).0.to_vec(),
            found: found(m),
        });
    let mut issues: Vec<Issue> = controller
        .into_iter()
        .chain(wrong.take(MAX_ISSUES))
        .take(MAX_ISSUES)
        .collect();
    issues.sort_by_key(|i| i.pos);
    let now = Check::Broken(Report {
        facing,
        segments: 0,
        total: count(n),
        issues,
    });
    Outcome::of(now, last)
}

impl Structures {
    /// 改按格跟踪的门槛，只给测试用；要在登记蓝图之前调。
    #[doc(hidden)]
    pub fn set_incremental_threshold(&mut self, cells: usize) {
        self.large = Some(cells);
    }

    /// 记下 `controllers` 里的大结构下次要核对 `pos`。
    pub(crate) fn note_cell(&mut self, controllers: &[BlockPos], pos: BlockPos) {
        for c in controllers {
            if let Some(grid) = self.tracked.get_mut(c).and_then(|t| t.grid.as_mut()) {
                grid.cells.insert(pos);
            }
        }
    }

    /// 记下碰得到 `chunk` 的大结构下次要核对它。
    pub(crate) fn note_chunk(&mut self, chunk: ChunkPos) {
        for c in self.index.touching(chunk) {
            if let Some(grid) = self.tracked.get_mut(&c).and_then(|t| t.grid.as_mut()) {
                grid.chunks.insert(chunk);
            }
        }
    }

    pub(crate) fn recheck_cells(
        &mut self,
        world: &dyn BlockAccess,
        pos: BlockPos,
        out: &mut Vec<StructureEvent>,
    ) {
        let Some(t) = self.tracked.get_mut(&pos) else {
            return;
        };
        let (bp, Some(layout)) = (&self.blueprints[t.blueprint], &self.layouts[t.blueprint]) else {
            return;
        };
        let world = &Remembered {
            world,
            memory: &self.memory,
        };
        let grid = t.grid.get_or_insert_default();
        if let Outcome::New(now) = refresh(bp, layout, pos, world, grid, &t.last, &mut t.seen) {
            self.settle(pos, now, out);
        }
    }
}
