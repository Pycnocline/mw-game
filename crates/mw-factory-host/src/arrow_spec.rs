//! 流向箭头经工厂命令设置：联机客户端发 `Configure`，和其他机器设置一样记日志、可重放。
//!
//! 文本是 `arrow:` 加六个面之一的序号（+x、-x、+y、-y、+z、-z），或 `arrow:none` 取下。

use crate::FactoryState;
use mw_world::BlockPos;

const PREFIX: &str = "arrow:";

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 设置文本：朝第 `side` 个面流，`None` 取下箭头。
pub fn arrow_item(side: Option<usize>) -> String {
    match side {
        Some(side) => format!("{PREFIX}{side}"),
        None => format!("{PREFIX}none"),
    }
}

/// 认一条设置文本。外层 `None` 表示不是箭头设置，内层 `None` 表示面序号不对。
pub fn parse_arrow(spec: &str) -> Option<Option<Option<usize>>> {
    let rest = spec.strip_prefix(PREFIX)?;
    Some(match rest {
        "none" => Some(None),
        n => n.parse().ok().filter(|&i| i < STEPS.len()).map(Some),
    })
}

impl FactoryState {
    pub(crate) fn is_conduit(&self, pos: BlockPos) -> bool {
        let industry = &self.industry;
        industry.pipes.has_cell(pos) || industry.fluid_pipes.has_cell(pos)
    }

    pub(crate) fn point_arrow(&mut self, pos: BlockPos, side: Option<usize>) {
        let toward = side.map(|i| pos.offset(STEPS[i]));
        self.conduits.point(pos, toward);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_text_round_trips_and_rejects_bad_sides() {
        assert_eq!(parse_arrow("arrow:none"), Some(Some(None)));
        assert_eq!(parse_arrow("arrow:2"), Some(Some(Some(2))));
        assert_eq!(arrow_item(Some(5)), "arrow:5");
        assert_eq!(parse_arrow("arrow:6"), Some(None));
        assert_eq!(parse_arrow("faces:6"), None);
    }
}
