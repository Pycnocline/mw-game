//! 货船的画面数据：从哪个船位开到哪个船位、走了多久、甲板上有几箱。
//!
//! 单机直接读，联机由服务端算好随 `MWG1` 回给客户端；航线怎么拐弯只在这里算，两边画得一样。

use mw_mod_seaport::Berth;
use mw_world::BlockPos;

use crate::FactoryState;

/// 一箱多少件，和航线规则的一箱相同。
const BOX: u64 = 64;

/// 一艘货船。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipMark {
    /// 靠着或刚离开的船位。
    pub from: Berth,
    /// 要去的船位。
    pub to: Berth,
    /// 全程多少毫秒。
    pub total_ms: u32,
    /// 还要走多少毫秒；靠岸时等于全程。
    pub left_ms: u32,
    /// 是不是在开。
    pub sailing: bool,
    /// 船上有几箱，不满一箱算一箱。
    pub boxes: u32,
}

/// 船身中心在哪、船头朝哪。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipPose {
    /// 船身中心，高度是水面那一层的底。
    pub at: [f64; 3],
    /// 船头在水平面上的方向，长度为 1。
    pub heading: [f64; 2],
}

type P = [f64; 2];

fn mix(a: P, b: P, t: f64) -> P {
    [0, 1].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// 船位的岸上坐标、船头方向和离岸方向。
fn frame(b: &Berth) -> (P, P, P) {
    let real = |v: [i32; 2]| v.map(f64::from);
    let at = [f64::from(b.at[0]) + 0.5, f64::from(b.at[2]) + 0.5];
    (at, real(b.heading()), real(b.seaward()))
}

impl ShipMark {
    /// 又过了 `ms` 毫秒：在开的船往前走，最多到岸。
    pub fn after(mut self, ms: u32) -> Self {
        if self.sailing {
            self.left_ms = self.left_ms.saturating_sub(ms);
        }
        self
    }

    /// 现在的位置和朝向。离岸时顺着岸往前开，再朝外海拐，到对岸时同样顺着岸靠上去；
    /// 起步和靠岸慢，中间快。每个船位的船头方向固定，所以来回都不用原地掉头。
    pub fn pose(&self) -> ShipPose {
        let ((a, ahead, out), (b, last, far_out)) = (frame(&self.from), frame(&self.to));
        let gone = self.total_ms - self.left_ms.min(self.total_ms);
        let t = if self.sailing && self.total_ms > 0 {
            f64::from(gone) / f64::from(self.total_ms)
        } else {
            0.
        };
        if t == 0. {
            let y = f64::from(self.from.at[1]);
            return ShipPose {
                at: [a[0], y, a[1]],
                heading: ahead,
            };
        }
        let t = t * t * (3. - 2. * t);
        let reach = ((b[0] - a[0]).hypot(b[1] - a[1]) / 3.).clamp(40., 200.);
        let step = |p: P, d: P, k: f64| [p[0] + d[0] * k, p[1] + d[1] * k];
        let (leave, meet) = (step(a, ahead, reach), step(b, last, -reach));
        let mut line = [
            a,
            leave,
            step(leave, out, reach),
            step(meet, far_out, reach),
            meet,
            b,
        ];
        // 逐层取中间点，剩两点时它们的连线就是船头方向。
        for left in (2..line.len()).rev() {
            for i in 0..left {
                line[i] = mix(line[i], line[i + 1], t);
            }
        }
        let [x, z] = mix(line[0], line[1], t);
        let along = [line[1][0] - line[0][0], line[1][1] - line[0][1]];
        let long = along[0].hypot(along[1]);
        let level = [self.from.at[1], self.to.at[1]].map(f64::from);
        ShipPose {
            at: [x, level[0] + (level[1] - level[0]) * t, z],
            heading: if long > 1e-6 {
                along.map(|v| v / long)
            } else {
                last
            },
        }
    }
}

impl FactoryState {
    /// `center` 水平 `radius` 格以内的货船。
    pub fn ship_marks(&self, center: [i32; 3], radius: i32) -> Vec<ShipMark> {
        let berth = |p: [i32; 3]| self.dock_berth(BlockPos::new(p[0], p[1], p[2]));
        let marks = self.voyages().filter_map(|v| {
            let from = berth(v.from)?;
            let ms = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
            Some(ShipMark {
                from,
                to: berth(v.to).unwrap_or(from),
                total_ms: ms(v.total_ms),
                left_ms: ms(v.left_ms.unwrap_or(v.total_ms)),
                sailing: v.left_ms.is_some(),
                boxes: ms(v.loaded.div_ceil(BOX)),
            })
        });
        let near = |ship: &ShipMark| {
            let place = ship.pose().at;
            let off = |i: usize| (place[i] - f64::from(center[i])).abs();
            off(0) <= f64::from(radius) && off(2) <= f64::from(radius)
        };
        marks.filter(near).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 两岸隔 400 格水面相对：近岸的岸桥朝北、船位在它南边，对岸的朝南。
    fn at(left_ms: u32, sailing: bool) -> ShipPose {
        ShipMark {
            from: Berth {
                at: [0, 60, 0],
                turn: 0,
            },
            to: Berth {
                at: [0, 62, 400],
                turn: 2,
            },
            total_ms: 10_000,
            left_ms,
            sailing,
            boxes: 0,
        }
        .pose()
    }

    #[test]
    fn the_ship_leaves_and_arrives_along_the_quay() {
        let moored = at(10_000, false);
        assert_eq!(moored.at, [0.5, 60., 0.5]);
        assert_eq!(moored.heading, [1., 0.]);
        let there = at(0, true);
        assert!((there.at[0] - 0.5).abs() < 1e-9 && (there.at[2] - 400.5).abs() < 1e-9);
        assert_eq!(there.at[1], 62.);
        assert!((there.heading[0] + 1.).abs() < 1e-9 && there.heading[1].abs() < 1e-9);
    }

    #[test]
    fn it_stays_off_both_shores_and_never_jumps() {
        let mut before = at(10_000, true);
        for left in (0..10_000).rev().step_by(50) {
            let now = at(left, true);
            assert!((0.4..=400.6).contains(&now.at[2]), "上岸了：{now:?}");
            let moved = (now.at[0] - before.at[0]).hypot(now.at[2] - before.at[2]);
            assert!(moved < 6., "一步走了 {moved} 格");
            let turned = now.heading[0] * before.heading[0] + now.heading[1] * before.heading[1];
            assert!(turned > 0.98, "船头突然转向：{now:?}");
            before = now;
        }
        // 半路在两岸中间，船头朝对岸。
        let half = at(5_000, true);
        assert!((half.at[2] - 200.5).abs() < 1. && half.heading[1] > 0.7);
    }
}
