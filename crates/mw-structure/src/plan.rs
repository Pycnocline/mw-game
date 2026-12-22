//! 未成形结构的逐格清单：最接近成形的那种摆法要哪些方块、哪些还不对。

use crate::blueprint::Blueprint;
use crate::check::{required, Check};
use crate::tracker::Structures;
use mw_world::{BlockId, BlockPos};

/// 一个必须放对的格子。`ok` 为假时 `found` 是那里现在的方块，区块没加载为 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanCell {
    pub pos: BlockPos,
    /// 这一格允许的方块，第一个是蓝图的首选。
    pub expected: Vec<BlockId>,
    pub found: Option<BlockId>,
    pub ok: bool,
}

impl Structures {
    /// 这种控制器方块对应的蓝图。
    pub fn blueprint_by(&self, controller: BlockId) -> Option<&Blueprint> {
        self.blueprints.get(self.blueprint_for(controller)?)
    }

    /// 控制器处未成形结构的清单，可空格不列。已成形或没有跟踪时返回 `None`。
    pub fn plan(&self, controller: BlockPos) -> Option<Vec<PlanCell>> {
        let tracked = self.tracked.get(&controller)?;
        let Check::Broken(report) = &tracked.last else {
            return None;
        };
        let bp = self.blueprints.get(tracked.blueprint)?;
        if let Some(grid) = &tracked.grid {
            return Some(grid.plan(bp, controller, report));
        }
        let cells = required(bp, controller, report.facing, report.segments);
        Some(
            cells
                .map(|(pos, expected)| {
                    let found = report.issues.binary_search_by_key(&pos, |i| i.pos);
                    let issue = found.ok().map(|n| &report.issues[n]);
                    PlanCell {
                        pos,
                        expected: expected.to_vec(),
                        found: issue.and_then(|i| i.found),
                        ok: issue.is_none(),
                    }
                })
                .collect(),
        )
    }
}
