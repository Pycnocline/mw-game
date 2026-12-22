//! 厂房里搬运车的画面数据：沿顶棚走的路线、走到哪、运的什么颜色的货。
//!
//! 每辆车对应厂房规则里的一车在途货。单机直接读，联机由服务端算好随 `MWG1` 回给客户端。

use mw_plant_line::Res;

use crate::{item_color, CargoMark, FaceMark, FactoryState};

/// 一辆搬运车。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CartMark {
    /// 出发的格。
    pub from: [i32; 3],
    /// 到达的格。
    pub to: [i32; 3],
    /// 平走时所在的高度。
    pub cruise: i32,
    /// 走了千分之几。
    pub permille: u32,
    /// 每秒往前走多少千分，两次更新之间据此插值。
    pub rate: u32,
    /// 件数。
    pub count: u32,
    /// 物品名定的颜色（0xRRGGBB）。
    pub color: u32,
}

impl CartMark {
    /// 车现在的位置（格中心）：先升到平走高度，走完 X 再走 Z，最后降到目的地。
    pub fn position(&self) -> [f32; 3] {
        let ([x0, y0, z0], [x1, y1, z1]) = (self.from, self.to);
        let y = self.cruise;
        let stops = [
            [x0, y0, z0],
            [x0, y, z0],
            [x1, y, z0],
            [x1, y, z1],
            [x1, y1, z1],
        ];
        let long = |a: [i32; 3], b: [i32; 3]| (0..3).map(|i| a[i].abs_diff(b[i])).sum::<u32>();
        let whole: u32 = stops.windows(2).map(|w| long(w[0], w[1])).sum();
        let mut left = whole as f32 * self.permille.min(1000) as f32 / 1000.;
        for w in stops.windows(2) {
            let leg = long(w[0], w[1]) as f32;
            if left < leg {
                let k = left / leg;
                return [0, 1, 2].map(|i| w[0][i] as f32 + (w[1][i] - w[0][i]) as f32 * k + 0.5);
            }
            left -= leg;
        }
        self.to.map(|v| v as f32 + 0.5)
    }

    /// 又过了 `ms` 毫秒：按速度往前走，最多走到目的地。
    pub fn after(mut self, ms: u32) -> Self {
        self.permille = (self.permille + self.rate.saturating_mul(ms) / 1000).min(1000);
        self
    }
}

/// 玩家周围要画的在途货、机器进出面和搬运车。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkshopMarks {
    /// 管里的货。
    pub cargo: Vec<CargoMark>,
    /// 改过进出面的机器。
    pub faces: Vec<FaceMark>,
    /// 厂房里的搬运车。
    pub carts: Vec<CartMark>,
}

impl FactoryState {
    /// `center` 各轴 `radius` 格以内的搬运车。
    pub fn cart_marks(&self, center: [i32; 3], radius: i32) -> Vec<CartMark> {
        let items = self.industry.items();
        let near = |mark: &CartMark| {
            let at = mark.position();
            (0..3).all(|i| (at[i] - center[i] as f32).abs() <= radius as f32)
        };
        let marks = self.plant.site.carts().filter_map(|(trip, cruise)| {
            let Res::Item(id) = trip.res else {
                return None;
            };
            let known = (id as usize) < items.len();
            let done = trip.total_ms - trip.left_ms.min(trip.total_ms);
            let share = |n: u64| n.checked_div(trip.total_ms).map_or(1000, |v| v as u32);
            Some(CartMark {
                from: [trip.from.x, trip.from.y, trip.from.z],
                to: [trip.to.x, trip.to.y, trip.to.z],
                cruise,
                permille: share(done * 1000),
                rate: share(1_000_000),
                count: u32::try_from(trip.n).unwrap_or(u32::MAX),
                color: known.then(|| item_color(&items.get(mw_items::ItemId(id)).key))?,
            })
        });
        marks.filter(near).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 从 (0,1,0) 到 (4,1,3)，在高 3 处平走：2+4+3+2 共 11 格。
    #[test]
    fn a_cart_rises_crosses_and_comes_down() {
        let at = |permille| {
            CartMark {
                from: [0, 1, 0],
                to: [4, 1, 3],
                cruise: 3,
                permille,
                rate: 100,
                count: 1,
                color: 0,
            }
            .position()
        };
        assert_eq!(at(0), [0.5, 1.5, 0.5]);
        assert_eq!(at(1000), [4.5, 1.5, 3.5]);
        // 走一半是 5.5 格：升 2 格，再沿 X 走 3.5 格。
        let [x, y, z] = at(500);
        assert!((x - 4.).abs() < 1e-4 && y == 3.5 && z == 0.5);
    }
}
