//! 框选出的水平矩形区域，以及已经标下的区域清单。

use mw_coord::{coord, delta, Coord};

/// 区域单边的格数上限。
pub const MAX_SIDE: i32 = 128;
/// 同时保留的标记上限。
pub const MAX_MARKS: usize = 32;

/// 水平方向的矩形区域，两端都含在内。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    /// 最小角 `[x, z]`。
    pub min: [Coord; 2],
    /// 最大角 `[x, z]`。
    pub max: [Coord; 2],
}

impl Area {
    /// 从按下格 `from` 拖到 `to`。超过 [`MAX_SIDE`] 的一边从按下格起截断。
    pub fn drag(from: [Coord; 2], to: [Coord; 2]) -> Self {
        let end = |a: Coord, b: Coord| {
            let reach = coord(MAX_SIDE - 1);
            b.clamp(a.saturating_sub(reach), a.saturating_add(reach))
        };
        let to = [end(from[0], to[0]), end(from[1], to[1])];
        Self {
            min: [from[0].min(to[0]), from[1].min(to[1])],
            max: [from[0].max(to[0]), from[1].max(to[1])],
        }
    }

    /// 两个方向的格数 `[宽, 深]`。
    pub fn size(&self) -> [i32; 2] {
        [0, 1].map(|i| delta(self.max[i], self.min[i]).saturating_add(1))
    }

    /// 边框上的每一列，按固定顺序，不重复。
    pub fn border(&self) -> impl Iterator<Item = [Coord; 2]> {
        let a = *self;
        let x = a.min[0]..=a.max[0];
        let near = x.clone().map(move |x| [x, a.min[1]]);
        let far = x
            .filter(move |_| a.max[1] > a.min[1])
            .map(move |x| [x, a.max[1]]);
        let sides = (a.min[1] + 1..a.max[1]).flat_map(move |z| {
            let right = (a.max[0] > a.min[0]).then_some([a.max[0], z]);
            std::iter::once([a.min[0], z]).chain(right)
        });
        near.chain(far).chain(sides)
    }
}

/// 已标下的区域，按标记先后排列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    areas: Vec<Area>,
}

impl Marks {
    /// 全部标记。
    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    /// 标下一块区域。已满时返回 `false`，清单不变。
    pub fn add(&mut self, area: Area) -> bool {
        let room = self.areas.len() < MAX_MARKS;
        if room {
            self.areas.push(area);
        }
        room
    }

    /// 去掉最后标下的一块。
    pub fn pop(&mut self) -> Option<Area> {
        self.areas.pop()
    }
}
