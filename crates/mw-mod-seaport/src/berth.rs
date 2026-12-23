//! 泊位：船靠在岸桥伸出去的大梁下面，船身顺着岸。

use mw_runtime::Coord;
use mw_world::{body::turned, BlockPos};

use crate::site::{key, SeaportSite};

/// 船身中线离岸桥主格多少格；岸桥背对放它的人，朝水面伸出去。
pub const BERTH_OUT: i32 = 28;

/// 一台岸桥：朝向，和大梁下面的水面高度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crane {
    /// 正面的朝向，0 北、1 东、2 南、3 西。
    pub turn: u8,
    /// 船位那里的水面在哪一层；没有水为 `None`。
    pub water: Option<Coord>,
}

/// 船靠岸时在哪。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Berth {
    /// 船身中心那一格，高度是水面那一层。
    pub at: [Coord; 3],
    /// 岸桥的朝向，0 北、1 东、2 南、3 西。
    pub turn: u8,
}

impl Berth {
    /// 船头朝哪，水平方向的单位步。
    pub fn heading(&self) -> [i32; 2] {
        let [x, _, z] = turned([1, 0, 0], self.turn);
        [x, z]
    }

    /// 离岸的方向，水平方向的单位步。
    pub fn seaward(&self) -> [i32; 2] {
        let [x, _, z] = turned([0, 0, 1], self.turn);
        [x, z]
    }
}

/// 朝向 `turn`、放在 `crane` 的岸桥，船位中心在哪（高度同岸桥）。
pub(crate) fn below(crane: BlockPos, turn: u8) -> BlockPos {
    crane.offset(turned([0, 0, BERTH_OUT], turn))
}

impl SeaportSite {
    /// `desk` 这座码头的船位：它管的岸桥中间。朝向不一的，按坐标最小那台算；没有能用的岸桥为 `None`。
    pub fn berth(&self, desk: BlockPos) -> Option<Berth> {
        let own = Some(key(desk));
        let mut cranes = self.cranes.iter().filter_map(|(p, c)| {
            let water = c.water.filter(|_| self.nearest(*p) == own)?;
            let at = below(crate::site::at(*p), c.turn);
            Some((c.turn, [at.x, water, at.z]))
        });
        let (turn, first) = cranes.next()?;
        let same = cranes.filter(|(t, _)| *t == turn).map(|(_, at)| at);
        let (mut sum, mut n) = (first.map(i64::from), 1);
        for at in same {
            sum[0] += i64::from(at[0]);
            sum[2] += i64::from(at[2]);
            n += 1;
        }
        let mid = |i: usize| (sum[i].div_euclid(n)) as Coord;
        Some(Berth {
            at: [mid(0), first[1], mid(2)],
            turn,
        })
    }
}
