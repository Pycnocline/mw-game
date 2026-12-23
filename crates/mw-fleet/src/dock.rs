//! 载具停在站台或另一辆载具旁边时，哪两个对接口对上了。
//!
//! 只看位置、朝向和相对速度，不改物理：车停得差不多就算，不会被吸过去或锁住。

use crate::fleet::Fleet;
use crate::pocket::pocket;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

/// 两个口面对面时最多隔多远，格。
const GAP: f64 = 1.5;
/// 两个口可以嵌进去多少。悬挂会晃，读到的姿态不会刚好贴着。
const SUNK: f64 = 0.4;
/// 前后最多错开多少，格。大车很难停得更准，一排口挨着时由最近的先对。
const ASIDE: f64 = 1.5;
/// 上下最多错开多少，格。悬挂把空车顶起将近一格，装满又压下去，照着地面搭的站台也要对得上。
const HEIGHT: f64 = 1.25;
/// 两个口的朝向最多差到夹角余弦这么多，约 25 度。
const FACING: f64 = -0.9;
/// 相对速度超过这么多就不算停稳，格每秒。
const STILL: f64 = 0.5;

/// 一个对接口：朝哪边，是发货还是收货。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouth {
    /// 口朝着的方向，所在空间的坐标。
    pub toward: [i32; 3],
    /// 做什么用。
    pub trade: Trade,
}

/// 对接口做什么用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    /// 发货。
    Sends,
    /// 收货。
    Takes,
    /// 接电，两边一样。
    Power,
}

/// 此刻对上的口，载具上的用口袋坐标。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Docked {
    /// （发货口，收货口）。
    pub goods: Vec<(BlockPos, BlockPos)>,
    /// 接上电的两个口。
    pub power: Vec<(BlockPos, BlockPos)>,
}

/// 口放到世界里以后的样子。
struct Placed {
    at: BlockPos,
    /// 口正中的位置、朝向和速度。
    lip: [f64; 3],
    way: [f64; 3],
    speed: [f64; 3],
    trade: Trade,
}

impl Placed {
    fn ground(at: BlockPos, mouth: Mouth) -> Self {
        let way = mouth.toward.map(f64::from);
        let lip = lip([at.x, at.y, at.z], way);
        Self {
            at,
            lip,
            way,
            speed: [0.0; 3],
            trade: mouth.trade,
        }
    }

    /// 对得上时给出差多少，越小越正。
    fn meets(&self, other: &Self) -> Option<f64> {
        let off = sub(other.lip, self.lip);
        let gap = dot(off, self.way);
        let rest = [0, 1, 2].map(|i| off[i] - gap * self.way[i]);
        let (aside, height) = (rest[0].hypot(rest[2]), rest[1].abs());
        let drift = sub(other.speed, self.speed);
        let suits = matches!(
            (self.trade, other.trade),
            (Trade::Sends, Trade::Takes)
                | (Trade::Takes, Trade::Sends)
                | (Trade::Power, Trade::Power)
        );
        let fits = suits
            && dot(self.way, other.way) <= FACING
            && (-SUNK..=GAP).contains(&gap)
            && aside <= ASIDE
            && height <= HEIGHT
            && dot(drift, drift).sqrt() <= STILL;
        fits.then(|| gap.abs() + aside + height)
    }
}

fn lip(cell: [i32; 3], way: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| f64::from(cell[i]) + 0.5 + way[i] * 0.5)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl Fleet {
    /// 哪些对接口此刻对上了。
    ///
    /// `aboard` 是各载具上全部的口，`ground` 说明世界里某一格是不是口。一个口只和一个口对接，
    /// 对得最正的优先，一样正时按坐标，所以结果与给出的次序无关。
    pub fn docked(
        &self,
        aboard: impl IntoIterator<Item = (SpaceKey, BlockPos, Mouth)>,
        ground: impl Fn(BlockPos) -> Option<Mouth>,
    ) -> Docked {
        let place = |(key, cell, mouth): (SpaceKey, BlockPos, Mouth)| {
            let pose = self.pose(key)?;
            let way = mouth.toward.map(f64::from);
            let inner = lip([cell.x, cell.y, cell.z], way);
            let placed = Placed {
                at: pocket(key, cell),
                lip: pose.point_out(inner),
                way: pose.way_out(way),
                speed: pose.surface_velocity(inner),
                trade: mouth.trade,
            };
            Some((key, placed))
        };
        let ports: Vec<(SpaceKey, Placed)> = aboard.into_iter().filter_map(place).collect();
        let mut fits: Vec<(f64, BlockPos, BlockPos, bool)> = Vec::new();
        let mut add = |a: &Placed, b: &Placed| {
            if let Some(off) = a.meets(b) {
                let power = a.trade == Trade::Power;
                // 接电的两头没有先后，按坐标排，次序才固定。
                let first = match a.trade {
                    Trade::Sends => true,
                    Trade::Takes => false,
                    Trade::Power => a.at < b.at,
                };
                let (from, to) = if first { (a.at, b.at) } else { (b.at, a.at) };
                fits.push((off, from, to, power));
            }
        };
        for (i, (key, port)) in ports.iter().enumerate() {
            for (_, other) in ports[i + 1..].iter().filter(|(k, _)| k != key) {
                add(port, other);
            }
            let mid = [0, 1, 2].map(|i| (port.lip[i] + port.way[i]).floor() as i32);
            let mid = BlockPos::new(mid[0], mid[1], mid[2]);
            let near = (0..125).map(|n| mid.offset([n % 5 - 2, n / 25 - 2, n / 5 % 5 - 2]));
            for at in near {
                if let Some(mouth) = ground(at) {
                    add(port, &Placed::ground(at, mouth));
                }
            }
        }
        let order = |p: BlockPos| (p.x, p.y, p.z);
        fits.sort_by(|a, b| {
            let tie = || (order(a.1), order(a.2)).cmp(&(order(b.1), order(b.2)));
            a.0.total_cmp(&b.0).then_with(tie)
        });
        let mut out = Docked::default();
        for (_, from, to, power) in fits {
            let list = if power {
                &mut out.power
            } else {
                &mut out.goods
            };
            let taken = |p| list.iter().any(|&(a, b)| a == p || b == p);
            if !taken(from) && !taken(to) {
                list.push((from, to));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(cell: [i32; 3], toward: [i32; 3], trade: Trade) -> Placed {
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        Placed::ground(at, Mouth { toward, trade })
    }

    #[test]
    fn ports_meet_only_face_to_face_and_nearly_still() {
        let east = placed([0, 0, 0], [1, 0, 0], Trade::Sends);
        let meets = |b: &Placed| east.meets(b).is_some();
        assert!(meets(&placed([1, 0, 0], [-1, 0, 0], Trade::Takes)), "贴着");
        assert!(
            meets(&placed([2, 0, 0], [-1, 0, 0], Trade::Takes)),
            "隔一格"
        );
        assert!(
            !meets(&placed([3, 0, 0], [-1, 0, 0], Trade::Takes)),
            "隔两格"
        );
        assert!(
            meets(&placed([1, 1, 0], [-1, 0, 0], Trade::Takes)),
            "高一格"
        );
        assert!(
            !meets(&placed([1, 2, 0], [-1, 0, 0], Trade::Takes)),
            "高两格"
        );
        assert!(
            !meets(&placed([1, 0, 2], [-1, 0, 0], Trade::Takes)),
            "偏两格"
        );
        assert!(
            !meets(&placed([1, 0, 0], [0, 0, 1], Trade::Takes)),
            "没有面对面"
        );
        assert!(
            !meets(&placed([1, 0, 0], [-1, 0, 0], Trade::Sends)),
            "都是发货口"
        );
        assert!(
            !meets(&placed([-1, 0, 0], [-1, 0, 0], Trade::Takes)),
            "背对背"
        );
        let plug = placed([0, 0, 0], [1, 0, 0], Trade::Power);
        assert!(plug
            .meets(&placed([1, 0, 0], [-1, 0, 0], Trade::Power))
            .is_some());
        assert!(plug
            .meets(&placed([1, 0, 0], [-1, 0, 0], Trade::Takes))
            .is_none());
        let mut moving = placed([1, 0, 0], [-1, 0, 0], Trade::Takes);
        moving.speed = [0.0, 0.0, 2.0];
        assert!(!meets(&moving), "还在开");
    }
}
