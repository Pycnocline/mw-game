//! 牲畜：受惊时背着惊吓源快跑，看见手里的饲料就跟过去，平时闲逛。

use crate::steer::{steer, Cells, Stride};
use crate::wander::{paced, PACE_MM_S2};
use crate::{heading_of, wander, Wanderer};
use mw_coord::{delta, gap_sq, Coord};

/// 逃跑比平时走路快几倍。
const FLEE_FACTOR: i64 = 3;
/// 跟食物时走到离人这么近就停下，毫米。
const FOLLOW_GAP_MM: i64 = 2_000;

/// 受惊后一直跑多久，毫秒。
const SCARE_MS: u64 = 3_000;
/// 出事地点多远以内的牲畜会受惊，毫米。
const SCARE_MM: i64 = 8_000;
/// 多远以内看得见饲料，毫米。
const LURE_MM: i64 = 10_000;

/// 一次惊吓：出事的位置和平息的时刻。
#[derive(Clone, Copy, Debug)]
pub struct Scare {
    at: [Coord; 3],
    until_ms: u64,
}

impl Scare {
    /// 游戏时刻 `now_ms` 在脚位 `at` 出的事。
    pub fn new(at: [Coord; 3], now_ms: u64) -> Self {
        Self {
            at,
            until_ms: now_ms.saturating_add(SCARE_MS),
        }
    }

    /// 是否已经平息。
    pub fn over(&self, now_ms: u64) -> bool {
        now_ms >= self.until_ms
    }
}

/// 水平距离的平方；高差超过四格算够不着。
fn flat_sq(a: [Coord; 3], b: [Coord; 3]) -> Option<i64> {
    let level = delta(a[1], b[1]).unsigned_abs() <= 4_000;
    level.then(|| gap_sq(a[0], b[0]) + gap_sq(a[2], b[2]))
}

/// 脚在 `feet_mm` 的牲畜此刻察觉到什么。`lures` 是拿着饲料的人的脚位，取最近的。
pub fn sense(feet_mm: [Coord; 3], now_ms: u64, scares: &[Scare], lures: &[[Coord; 3]]) -> Senses {
    let near = |p: [Coord; 3], reach: i64| flat_sq(p, feet_mm).filter(|&d| d <= reach * reach);
    let scare = scares
        .iter()
        .rev()
        .find(|s| !s.over(now_ms) && near(s.at, SCARE_MM).is_some());
    Senses {
        scare: scare.map(|s| s.at),
        scare_until_ms: scare.map_or(0, |s| s.until_ms),
        lure: lures
            .iter()
            .filter_map(|&p| near(p, LURE_MM).map(|d| (d, p)))
            .min_by_key(|&(d, _)| d)
            .map(|(_, p)| p),
    }
}

/// 一只牲畜这一步察觉到的事。位置是脚位，毫米。
#[derive(Clone, Copy, Debug, Default)]
pub struct Senses {
    /// 刚出事的位置；有值时一直背着它跑。
    pub scare: Option<[Coord; 3]>,
    /// 这次惊吓平息的时刻，用来算逃跑的起步和收步。
    pub scare_until_ms: u64,
    /// 手里拿着饲料的人。
    pub lure: Option<[Coord; 3]>,
}

/// 走到游戏时刻 `now_ms` 这一步后的脚位和朝向。受惊压过饲料，饲料压过闲逛。
pub fn graze(
    w: Wanderer,
    senses: Senses,
    now_ms: u64,
    dt_ms: u64,
    feet_mm: [Coord; 3],
    yaw_mdeg: i32,
    cells: &Cells<'_>,
) -> ([Coord; 3], i32) {
    let toward = |to: [Coord; 3]| [0, 2].map(|i| i64::from(to[i]) - i64::from(feet_mm[i]));
    let (heading, speed) = if let Some(from) = senses.scare {
        let [dx, dz] = toward(from);
        // 正好叠在惊吓源上时按编号挑一个方向。
        let away = heading_of(-dx, -dz).unwrap_or(crate::Heading::new(w.id as i64));
        let left = senses.scare_until_ms.saturating_sub(now_ms);
        let since = SCARE_MS.saturating_sub(left).saturating_add(dt_ms);
        (
            away,
            paced(w.speed_mm_s * FLEE_FACTOR, since, left.max(dt_ms)),
        )
    } else if let Some(to) = senses.lure {
        let [dx, dz] = toward(to);
        let Some(face) = heading_of(dx, dz) else {
            return (feet_mm, yaw_mdeg);
        };
        if dx * dx + dz * dz <= FOLLOW_GAP_MM * FOLLOW_GAP_MM {
            return (feet_mm, face.yaw_mdeg());
        }
        // 快到跟前时按 v² = 2as 收步。
        let gap = (dx * dx + dz * dz).unsigned_abs().isqrt() as i64 - FOLLOW_GAP_MM;
        let brake = (2 * PACE_MM_S2 * gap.max(0)).unsigned_abs().isqrt() as i64;
        (face, w.speed_mm_s.min(brake.max(w.speed_mm_s / 4)))
    } else {
        return wander(w, now_ms, dt_ms, feet_mm, yaw_mdeg, cells);
    };
    let stride = Stride {
        half_width_mm: w.half_width_mm,
        length_mm: speed * dt_ms as i64 / 1_000,
        drop: 1,
    };
    let facing = crate::Heading::from_yaw(yaw_mdeg);
    match steer(cells, feet_mm, facing, heading, stride) {
        Some((next, h)) => (next, h.yaw_mdeg()),
        None => (feet_mm, heading.yaw_mdeg()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;
    use mw_coord::Coord;

    const W: Wanderer = Wanderer {
        seed: 7,
        id: 3,
        speed_mm_s: 1_000,
        half_width_mm: 350,
    };

    /// 地面在 y < 5；`x == 8` 是一道不能踩的围栏。
    fn yard(p: [Coord; 3]) -> Option<Cell> {
        let fence = p[0] == 8 && p[1] == 5;
        Some(Cell {
            solid: p[1] < 5 || fence,
            liquid: fence,
        })
    }

    fn run(senses: Senses) -> [Coord; 3] {
        let mut at = ([5_500, 5_000, 5_500], 0);
        for n in 1..=100 {
            at = graze(W, senses, n * 50, 50, at.0, at.1, &yard);
        }
        at.0
    }

    #[test]
    fn it_runs_away_but_not_over_the_fence() {
        let at = run(Senses {
            scare: Some([2_500, 5_000, 5_500]),
            scare_until_ms: 60_000,
            lure: None,
        });
        assert!(at[0] > 6_500 && at[0] < 8_000, "跑开了又没翻出去：{at:?}");
    }

    #[test]
    fn scares_fade_and_far_things_are_not_noticed() {
        let scares = [Scare::new([0, 5_000, 0], 1_000)];
        let near = [3_000, 5_000, 0];
        assert!(sense(near, 2_000, &scares, &[]).scare.is_some());
        assert!(sense(near, 4_000, &scares, &[]).scare.is_none());
        assert!(sense([20_000, 5_000, 0], 2_000, &scares, &[])
            .scare
            .is_none());
        let lures = [[9_000, 5_000, 0], [4_000, 5_000, 0], [30_000, 5_000, 0]];
        assert_eq!(sense(near, 0, &[], &lures).lure, Some([4_000, 5_000, 0]));
    }

    #[test]
    fn it_follows_the_fodder_and_keeps_a_gap() {
        let at = run(Senses {
            scare: None,
            scare_until_ms: 0,
            lure: Some([0, 5_000, 5_500]),
        });
        assert!((1_500..=2_000).contains(&at[0]), "停在两格左右：{at:?}");
    }
}
