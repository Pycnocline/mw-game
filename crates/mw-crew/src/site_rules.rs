//! 单机与服务端共用的取值：工程仓在哪找、地面从多高往下看。

use crate::plan::Job;
use mw_coord::{coord, Coord};

/// 指挥台周围找工程仓的半径，格。
pub const DEPOT_REACH: i32 = 8;
/// 从起点往下最多看多少格找地面。
pub const SURVEY_DEPTH: i32 = 96;
/// 起点比工程仓或目标层高多少格。
const SURVEY_ABOVE: Coord = 40;

/// 离指挥台 `post` 最近的工程仓。`is_depot` 回答某一格是不是工程仓。
pub fn nearest_depot(
    post: [Coord; 3],
    is_depot: impl Fn([Coord; 3]) -> bool,
) -> Option<[Coord; 3]> {
    let span = -DEPOT_REACH..=DEPOT_REACH;
    let mut best = None;
    for dx in span.clone() {
        for dy in span.clone() {
            for dz in span.clone() {
                let p = [
                    post[0] + coord(dx),
                    post[1] + coord(dy),
                    post[2] + coord(dz),
                ];
                let rank = (dx * dx + dy * dy + dz * dz, p);
                if best.is_none_or(|b| rank < b) && is_depot(p) {
                    best = Some(rank);
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// 找地面从哪一层开始往下看。
pub fn survey_top(job: Job, depot: [Coord; 3]) -> Coord {
    match job {
        Job::Level(to) => to + SURVEY_ABOVE,
        _ => depot[1] + SURVEY_ABOVE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_depot_in_reach_wins() {
        let depots = [[3, 0, 0], [0, 2, 0], [9, 0, 0]];
        let found = nearest_depot([0; 3], |p| depots.contains(&p));
        assert_eq!(found, Some([0, 2, 0]));
        assert_eq!(nearest_depot([0; 3], |p| p == [9, 0, 0]), None);
    }

    #[test]
    fn the_survey_starts_above_the_target_layer() {
        assert_eq!(survey_top(Job::Dig(3), [0, 64, 0]), 104);
        assert_eq!(survey_top(Job::Level(10), [0, 64, 0]), 50);
    }
}
