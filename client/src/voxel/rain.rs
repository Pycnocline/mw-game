//! 雨能落到哪里：相机周围每一列露天的最低高度。纯数据与取样，不依赖世界类型和图形设备。
//!
//! 按世界坐标取模存放，相机移动时没变的列不用重算；每帧只刷新几行。

/// 一边的列数，2 的幂。
pub const SIDE: i32 = 32;
/// 高度的取样范围：相机上下各这么多格。
const REACH: i32 = 16;
/// 整列都淋不到雨时的高度。
pub const SHELTERED: f32 = 1e9;

/// 相机周围各列露天的最低高度。
#[derive(Clone, Debug)]
pub struct RainCover {
    heights: Vec<f32>,
    next: i32,
    fresh: bool,
}

impl Default for RainCover {
    fn default() -> Self {
        Self {
            heights: vec![SHELTERED; (SIDE * SIDE) as usize],
            next: 0,
            fresh: false,
        }
    }
}

fn slot(x: i32, z: i32) -> usize {
    (z.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize
}

impl RainCover {
    /// 刷新 `rows` 行；第一次使用或 [`Self::clear`] 之后刷新全部。
    /// `open` 回答一格是否直接露天，没加载时返回 `None`，那一列先不下雨。
    pub fn refresh(&mut self, eye: [f32; 3], rows: i32, open: impl Fn([i32; 3]) -> Option<bool>) {
        let [ex, ey, ez] = eye.map(|v| v.floor() as i32);
        let rows = if self.fresh { rows.min(SIDE) } else { SIDE };
        self.fresh = true;
        for _ in 0..rows {
            let z = ez - SIDE / 2 + (self.next - ez + SIDE / 2).rem_euclid(SIDE);
            self.next = (self.next + 1) % SIDE;
            for x in ex - SIDE / 2..ex + SIDE / 2 {
                self.heights[slot(x, z)] = lowest(ey, |y| open([x, y, z]) == Some(true));
            }
        }
    }

    /// 换维度或雨停后丢掉旧数据。
    pub fn clear(&mut self) {
        if self.fresh {
            *self = Self::default();
        }
    }

    /// 世界里一列的高度；离相机超过半边时是别的列的值。
    pub fn height(&self, x: i32, z: i32) -> f32 {
        self.heights[slot(x, z)]
    }

    /// 全部高度，先 x 后 z，下标是世界坐标对 [`SIDE`] 取模。
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }
}

/// 露天只会从上往下变成不露天，用二分找分界。
fn lowest(eye: i32, open: impl Fn(i32) -> bool) -> f32 {
    let (mut shut, mut clear) = (eye - REACH, eye + REACH);
    if !open(clear) {
        return SHELTERED;
    }
    if open(shut) {
        return shut as f32;
    }
    while clear - shut > 1 {
        let mid = shut + (clear - shut) / 2;
        if open(mid) {
            clear = mid;
        } else {
            shut = mid;
        }
    }
    clear as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 地面顶在 10；x 在 0..4 的地方 y=14 有屋顶。
    fn hut([x, y, _]: [i32; 3]) -> Option<bool> {
        Some(y >= if (0..4).contains(&x) { 15 } else { 10 })
    }

    #[test]
    fn rain_stops_at_the_roof_or_the_ground() {
        let mut c = RainCover::default();
        c.refresh([-3.5, 11.6, -40.2], 1, hut);
        for z in -57..-25 {
            assert_eq!(c.height(-3, z), 10.);
            assert_eq!(c.height(2, z), 15.);
        }
    }

    #[test]
    fn missing_or_deeply_covered_columns_stay_dry() {
        let mut c = RainCover::default();
        c.refresh([0.; 3], 1, |[x, _, _]| (x < 0).then_some(false));
        assert!(c.heights().iter().all(|h| *h == SHELTERED));
    }

    #[test]
    fn moving_the_camera_is_caught_up_within_one_round() {
        let mut c = RainCover::default();
        c.refresh([0., 11., 0.], 1, hut);
        for _ in 0..SIDE / 4 {
            c.refresh([40., 11., -70.], 4, |[x, y, z]| {
                Some(y >= (x + z).rem_euclid(7))
            });
        }
        for (x, z) in [(24, -86), (55, -55), (40, -70)] {
            assert_eq!(c.height(x, z), ((x + z).rem_euclid(7)) as f32);
        }
    }
}
