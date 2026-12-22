//! 未成形结构的逐格清单：最接近成形的那种摆法要哪些方块、哪些还不对。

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
    /// 控制器处未成形结构的清单，可空格不列。已成形或没有跟踪时返回 `None`。
    pub fn plan(&self, controller: BlockPos) -> Option<Vec<PlanCell>> {
        let tracked = self.tracked.get(&controller)?;
        let Check::Broken(report) = &tracked.last else {
            return None;
        };
        let bp = self.blueprints.get(tracked.blueprint)?;
        let cells = required(bp, controller, report.facing, report.segments);
        Some(
            cells
                .map(|(pos, expected)| {
                    let issue = report.issues.iter().find(|i| i.pos == pos);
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
