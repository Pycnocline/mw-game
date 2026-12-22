//! 脚下空了就往下掉。与有没有目标、谁在玩无关。

use crate::steer::Cells;

/// 下落速度，毫米每秒。匀速，不另存下落状态。
pub const FALL_MM_PER_S: i64 = 12_000;

/// 脚在 `feet_mm`，最多下落 `drop_mm` 后的脚位。脚下是固体或液体就停在那一格顶上；
/// 区块没载入时原地不动。只看脚心所在的一列。
pub fn fall(cells: &Cells<'_>, feet_mm: [i32; 3], drop_mm: i64) -> [i32; 3] {
    let (x, z) = (feet_mm[0].div_euclid(1_000), feet_mm[2].div_euclid(1_000));
    let mut y = i64::from(feet_mm[1]);
    let end = y - drop_mm.max(0);
    while y > end {
        let below = (y - 1).div_euclid(1_000);
        match cells([x, below as i32, z]) {
            Some(c) if !c.solid && !c.liquid => y = (below * 1_000).max(end),
            _ => break,
        }
    }
    [feet_mm[0], y as i32, feet_mm[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;

    fn floor_at(top: i32) -> impl Fn([i32; 3]) -> Option<Cell> {
        move |p| {
            Some(Cell {
                solid: p[1] < top,
                liquid: false,
            })
        }
    }

    #[test]
    fn falls_at_a_set_pace_and_lands_on_top_of_the_floor() {
        let g = floor_at(2);
        let mut at = [500, 40_000, 500];
        at = fall(&g, at, 600);
        assert_eq!(at[1], 39_400);
        for _ in 0..100 {
            at = fall(&g, at, 600);
        }
        assert_eq!(at, [500, 2_000, 500]);
    }

    #[test]
    fn unloaded_ground_holds_and_liquid_catches() {
        let none = |_: [i32; 3]| None;
        assert_eq!(fall(&none, [0, 9_500, 0], 600), [0, 9_500, 0]);
        let water = |p: [i32; 3]| {
            Some(Cell {
                solid: false,
                liquid: p[1] < 5,
            })
        };
        assert_eq!(fall(&water, [0, 5_200, 0], 600), [0, 5_000, 0]);
    }
}
