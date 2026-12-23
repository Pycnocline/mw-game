//! 厂房里搬运车和地面机器人的画面数据：走哪条路线、走到哪、运的什么颜色的货。
//!
//! 每辆车对应厂房规则里的一车在途货。单机直接读，联机由服务端算好随 `MWG1` 回给客户端。

use mw_plant_line::Res;

use crate::{item_color, CargoMark, FaceMark, FactoryState, ShipMark};

/// 一辆搬运车，或一台地面机器人。
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// 地面机器人依次经过的格；空的表示沿顶棚走的搬运车。
    pub route: Vec<[i32; 3]>,
}

/// 两格之间横平竖直要走几格。
fn long(a: [i32; 3], b: [i32; 3]) -> u32 {
    (0..3).map(|i| a[i].abs_diff(b[i])).sum()
}

/// 沿 `stops` 走 `left` 格后在哪（格中心），正走在哪一段；走过头就停在终点。
fn along(stops: &[[i32; 3]], mut left: f32) -> ([f32; 3], usize) {
    for (leg, w) in stops.windows(2).enumerate() {
        let len = long(w[0], w[1]) as f32;
        if left < len {
            let k = left / len;
            let at = [0, 1, 2].map(|i| w[0][i] as f32 + (w[1][i] - w[0][i]) as f32 * k + 0.5);
            return (at, leg);
        }
        left -= len;
    }
    let end = stops.last().copied().unwrap_or_default();
    (end.map(|v| v as f32 + 0.5), stops.len().saturating_sub(2))
}

impl CartMark {
    /// 地面机器人走到哪、正走在哪一段。装货和卸货各停一格的工夫。
    fn on_floor(&self) -> ([f32; 3], usize) {
        let steps: u32 = self.route.windows(2).map(|w| long(w[0], w[1])).sum();
        let gone = (steps + 2) as f32 * self.permille.min(1000) as f32 / 1000. - 1.;
        along(&self.route, gone.clamp(0., steps as f32))
    }

    /// 地面机器人的朝向（X、Z 各为 -1、0 或 1）；搬运车不分前后，为 `None`。
    pub fn heading(&self) -> Option<[i32; 2]> {
        if self.route.is_empty() {
            return None;
        }
        let (_, leg) = self.on_floor();
        let ends = self.route.get(leg).zip(self.route.get(leg + 1));
        Some(ends.map_or([0, 1], |(a, b)| {
            [(b[0] - a[0]).signum(), (b[2] - a[2]).signum()]
        }))
    }

    /// 车现在的位置（格中心）。机器人沿过道走；搬运车先升到平走高度，走完 X 再走 Z，最后降到目的地。
    pub fn position(&self) -> [f32; 3] {
        if !self.route.is_empty() {
            return self.on_floor().0;
        }
        let ([x0, y0, z0], [x1, y1, z1]) = (self.from, self.to);
        let y = self.cruise;
        let stops = [
            [x0, y0, z0],
            [x0, y, z0],
            [x1, y, z0],
            [x1, y, z1],
            [x1, y1, z1],
        ];
        let whole: u32 = stops.windows(2).map(|w| long(w[0], w[1])).sum();
        along(
            &stops,
            whole as f32 * self.permille.min(1000) as f32 / 1000.,
        )
        .0
    }

    /// 又过了 `ms` 毫秒：按速度往前走，最多走到目的地。
    pub fn after(mut self, ms: u32) -> Self {
        self.permille = (self.permille + self.rate.saturating_mul(ms) / 1000).min(1000);
        self
    }
}

/// 玩家周围要画的在途货、机器进出面、搬运车和货船。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkshopMarks {
    /// 管里的货。
    pub cargo: Vec<CargoMark>,
    /// 改过进出面的机器。
    pub faces: Vec<FaceMark>,
    /// 厂房里的搬运车。
    pub carts: Vec<CartMark>,
    /// 本维度的巨构停靠点，不限远近；顺序就是 `/dock` 的序号。
    pub docks: Vec<crate::DockSpot>,
    /// 航线上的货船。
    pub ships: Vec<ShipMark>,
    /// 打标器要用的附近标签。
    pub labels: crate::LabelMarks,
    /// 附近扳手断过面的库网线缆和它们的掩码（第 i 位对应 `mw_world::Face::ALL[i]`）。
    pub cuts: Vec<([i32; 3], u8)>,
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
                route: trip.route.iter().map(|p| [p.x, p.y, p.z]).collect(),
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
                route: Vec::new(),
            }
            .position()
        };
        assert_eq!(at(0), [0.5, 1.5, 0.5]);
        assert_eq!(at(1000), [4.5, 1.5, 3.5]);
        // 走一半是 5.5 格：升 2 格，再沿 X 走 3.5 格。
        let [x, y, z] = at(500);
        assert!((x - 4.).abs() < 1e-4 && y == 3.5 && z == 0.5);
    }
    /// 从口走 3 格、拐弯再走 2 格：全程 5 + 2 = 7 格，头尾各停一格的工夫。
    #[test]
    fn a_robot_waits_turns_and_waits() {
        let at = |permille| CartMark {
            from: [-1, 1, 0],
            to: [3, 1, 3],
            cruise: 1,
            permille,
            rate: 100,
            count: 1,
            color: 0,
            route: vec![[0, 1, 0], [3, 1, 0], [3, 1, 2]],
        };
        assert_eq!(at(0).position(), [0.5, 1.5, 0.5]);
        assert_eq!(at(140).position(), [0.5, 1.5, 0.5]);
        assert_eq!(at(0).heading(), Some([1, 0]));
        // 一半是 3.5 格，扣掉装货那格，走了 2.5 格。
        assert_eq!(at(500).position(), [3., 1.5, 0.5]);
        assert_eq!(at(700).heading(), Some([0, 1]));
        assert_eq!(at(900).position(), [3.5, 1.5, 2.5]);
        assert_eq!(at(1000).heading(), Some([0, 1]));
    }
}
