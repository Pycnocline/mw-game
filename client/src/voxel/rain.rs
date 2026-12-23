//! 雨能落到哪里：相机周围每一列露天的最低高度。纯数据与取样，不依赖世界类型和图形设备。
//!
//! 按世界坐标取模存放，相机移动时没变的列不用重算；每帧只刷新几行。

use mw_world::Coord;
pub use mw_world::Precipitation;

/// 一边的列数，2 的幂。
pub const SIDE: i32 = 32;
const _: () = assert!(SIDE == u32::BITS as i32);
/// 高度的取样范围：相机上下各这么多格。
const REACH: i32 = 16;
/// 整列都淋不到雨时的高度。
pub const SHELTERED: f32 = 1e9;

/// 相机周围各列露天的最低高度，以及哪些列下的是雪。
#[derive(Clone, Debug)]
pub struct RainCover {
    heights: Vec<f32>,
    /// 每行一个字，第 x 位表示该列下雪。
    snow: [u32; SIDE as usize],
    next: i32,
    fresh: bool,
}

impl Default for RainCover {
    fn default() -> Self {
        Self {
            heights: vec![SHELTERED; (SIDE * SIDE) as usize],
            snow: [0; SIDE as usize],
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
    /// `open` 回答雨能不能落进这一格，没加载时返回 `None`，那一列先不下雨。
    /// `sink` 回答落进最低的那一格之后还要再往下多少才碰到东西，水面比整格低一点。
    /// `kind` 回答这一列所在地区下什么；什么都不下的列按淋不到处理。
    pub fn refresh(
        &mut self,
        eye: [f32; 3],
        rows: i32,
        open: impl Fn([i32; 3]) -> Option<bool>,
        sink: impl Fn([i32; 3]) -> f32,
        kind: impl Fn(i32, i32) -> Precipitation,
    ) {
        let [ex, ey, ez] = eye.map(|v| v.floor() as i32);
        let rows = if self.fresh { rows.min(SIDE) } else { SIDE };
        self.fresh = true;
        for _ in 0..rows {
            let z = ez - SIDE / 2 + (self.next - ez + SIDE / 2).rem_euclid(SIDE);
            self.next = (self.next + 1) % SIDE;
            for x in ex - SIDE / 2..ex + SIDE / 2 {
                let here = kind(x, z);
                let low = if here == Precipitation::None {
                    SHELTERED
                } else {
                    lowest(ey, |y| open([x, y, z]) == Some(true))
                };
                let below = if low == SHELTERED {
                    0.
                } else {
                    sink([x, low as i32, z])
                };
                self.heights[slot(x, z)] = low - below;
                let bit = 1 << x.rem_euclid(SIDE);
                let row = &mut self.snow[z.rem_euclid(SIDE) as usize];
                if low != SHELTERED && here.at_height(low as Coord) == Precipitation::Snow {
                    *row |= bit;
                } else {
                    *row &= !bit;
                }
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

    /// 各行的降雪列，第 `z` 个字的第 `x` 位，下标同样按 [`SIDE`] 取模。
    pub fn snow(&self) -> &[u32; SIDE as usize] {
        &self.snow
    }

    /// 全部高度，先 x 后 z，下标是世界坐标对 [`SIDE`] 取模。
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }
}

/// 当作从上往下只会由露天变成不露天，用二分找分界。水底下有空房间时可能找错，雨会落进去。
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

    fn flat(_: [i32; 3]) -> f32 {
        0.
    }

    fn rainy(_: i32, _: i32) -> Precipitation {
        Precipitation::Rain
    }

    #[test]
    fn dry_columns_get_nothing_and_cold_or_high_ones_get_snow() {
        let mut c = RainCover::default();
        let kind = |x, _| match x {
            0 => Precipitation::None,
            1 => Precipitation::Snow,
            _ => Precipitation::Rain,
        };
        c.refresh([0., 11., 0.], 1, hut, flat, kind);
        assert_eq!(c.height(0, 3), SHELTERED);
        assert_eq!(c.snow()[3] & 0b111, 0b010);
        let high = |[_, y, _]: [i32; 3]| Some(y >= 120);
        c.clear();
        c.refresh([0., 118., 0.], 1, high, flat, rainy);
        assert_eq!(c.snow()[3], u32::MAX);
    }

    #[test]
    fn rain_lands_on_the_surface_of_a_pond() {
        let mut c = RainCover::default();
        let sink = |[x, y, _]: [i32; 3]| if x < 0 && y == 10 { 0.225 } else { 0. };
        c.refresh([0., 11.6, 0.], 1, hut, sink, rainy);
        assert_eq!(c.height(-3, 2), 9.775);
        assert_eq!(c.height(2, 2), 15.);
        assert_eq!(c.height(7, 2), 10.);
    }

    #[test]
    fn rain_stops_at_the_roof_or_the_ground() {
        let mut c = RainCover::default();
        c.refresh([-3.5, 11.6, -40.2], 1, hut, flat, rainy);
        for z in -57..-25 {
            assert_eq!(c.height(-3, z), 10.);
            assert_eq!(c.height(2, z), 15.);
        }
    }

    #[test]
    fn missing_or_deeply_covered_columns_stay_dry() {
        let mut c = RainCover::default();
        c.refresh(
            [0.; 3],
            1,
            |[x, _, _]| (x < 0).then_some(false),
            flat,
            rainy,
        );
        assert!(c.heights().iter().all(|h| *h == SHELTERED));
    }

    #[test]
    fn moving_the_camera_is_caught_up_within_one_round() {
        let mut c = RainCover::default();
        c.refresh([0., 11., 0.], 1, hut, flat, rainy);
        for _ in 0..SIDE / 4 {
            let open = |[x, y, z]: [i32; 3]| Some(y >= (x + z).rem_euclid(7));
            c.refresh([40., 11., -70.], 4, open, flat, rainy);
        }
        for (x, z) in [(24, -86), (55, -55), (40, -70)] {
            assert_eq!(c.height(x, z), ((x + z).rem_euclid(7)) as f32);
        }
    }
}
