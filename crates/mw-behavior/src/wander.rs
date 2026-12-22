//! 闲逛：时间按每只生物错开分段，每段要么朝某个方向走一会儿，要么站着。

use crate::steer::{standable_feet, steer, Cells, Stride};
use crate::Heading;

/// 一段行为的时长。
const SPAN_MS: u64 = 5_000;
/// 一段里走路的概率，百分比。
const WALK_PERCENT: u64 = 55;
/// 走路时长的下限与浮动范围。
const WALK_MIN_MS: u64 = 1_200;
const WALK_SPREAD_MS: u64 = 2_400;
/// 脚下被挖空后一步最多落几格。
const FALL_CELLS: i32 = 8;

/// 一只闲逛中的生物。
#[derive(Clone, Copy, Debug)]
pub struct Wanderer {
    /// 世界种子。
    pub seed: u64,
    /// 生物编号。
    pub id: u64,
    /// 闲逛速度。
    pub speed_mm_s: i64,
    /// 半身宽。
    pub half_width_mm: i32,
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Wanderer {
    /// 此刻想往哪走；`None` 是站着。
    fn intent(&self, now_ms: u64) -> Option<Heading> {
        let key = mix(self.seed ^ self.id.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let shifted = now_ms.wrapping_add(key % SPAN_MS);
        let h = mix(key ^ (shifted / SPAN_MS));
        let walk_ms = WALK_MIN_MS + (h >> 8) % WALK_SPREAD_MS;
        (h % 100 < WALK_PERCENT && shifted % SPAN_MS < walk_ms)
            .then(|| Heading::new((h >> 32) as i64))
    }
}

/// 走到游戏时刻 `now_ms` 这一步（长 `dt_ms`）后的脚位和朝向。
/// 一步最多转 22.5 度的两倍；脚下没了会落下去。
pub fn wander(
    w: Wanderer,
    now_ms: u64,
    dt_ms: u64,
    feet_mm: [i32; 3],
    yaw_mdeg: i32,
    cells: &Cells<'_>,
) -> ([i32; 3], i32) {
    let (x, z) = (feet_mm[0].div_euclid(1_000), feet_mm[2].div_euclid(1_000));
    let y = feet_mm[1].div_euclid(1_000);
    let mut feet = feet_mm;
    if cells([x, y - 1, z]).is_some_and(|c| !c.solid && !c.liquid) {
        if let Some(floor) = standable_feet(cells, x, z, y, FALL_CELLS) {
            feet[1] = floor[1] * 1_000;
        }
    }
    let Some(want) = w.intent(now_ms) else {
        return (feet, yaw_mdeg);
    };
    let facing = Heading::from_yaw(yaw_mdeg);
    let turned = facing.turned(facing.delta(want).clamp(-2, 2));
    let stride = Stride {
        half_width_mm: w.half_width_mm,
        length_mm: w.speed_mm_s * dt_ms as i64 / 1_000,
        drop: 1,
    };
    match steer(cells, feet, facing, turned, stride) {
        Some((next, heading)) => (next, heading.yaw_mdeg()),
        None => (feet, turned.yaw_mdeg()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;

    const W: Wanderer = Wanderer {
        seed: 7,
        id: 3,
        speed_mm_s: 1_000,
        half_width_mm: 350,
    };

    /// 十乘十的平台，四周是深坑。
    fn island(p: [i32; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 5 && (0..10).contains(&p[0]) && (0..10).contains(&p[2]),
            liquid: false,
        })
    }

    fn run(w: Wanderer, steps: u64) -> Vec<([i32; 3], i32)> {
        let mut at = ([5_000, 5_000, 5_000], 0);
        (1..=steps)
            .map(|n| {
                at = wander(w, n * 50, 50, at.0, at.1, &island);
                at
            })
            .collect()
    }

    #[test]
    fn it_walks_and_rests_and_never_leaves_the_island() {
        let path = run(W, 2_400);
        assert!(path.iter().all(|(p, _)| {
            p[1] == 5_000 && (0..10_000).contains(&p[0]) && (0..10_000).contains(&p[2])
        }));
        let still = path.windows(2).filter(|s| s[0].0 == s[1].0).count();
        assert!(still > 400 && still < 2_000, "有走有停：停了 {still} 步");
    }

    #[test]
    fn same_inputs_same_path_and_others_differ() {
        assert_eq!(run(W, 600), run(W, 600));
        assert_ne!(run(W, 600), run(Wanderer { id: 4, ..W }, 600));
    }

    #[test]
    fn it_falls_when_the_floor_is_gone() {
        let pit = |p: [i32; 3]| {
            Some(Cell {
                solid: p[1] < 2,
                liquid: false,
            })
        };
        let (feet, _) = wander(W, 50, 50, [500, 5_000, 500], 0, &pit);
        assert_eq!(feet[1], 2_000);
    }
}
