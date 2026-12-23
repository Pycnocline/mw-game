//! 延展杖测试用的小世界：z = 0 处有一堵墙，墙前（z = 1）是空气。

use mw_coord::Coord;
use mw_items::tools_misc_later_1::wand::Cell;

/// 墙：x 在 -5 至 5、y 在 0 至 5 的 Block(1)，仅 (4,3,0) 是另一种 Block(2)；
/// `fluid` 是 z = 1 处额外的一格流体。
pub fn wall(
    fluid: Option<((Coord, Coord, Coord), Cell)>,
) -> impl Fn((Coord, Coord, Coord)) -> Cell {
    move |p| {
        if let Some((fp, c)) = fluid {
            if p == fp {
                return c;
            }
        }
        let in_wall = (-5..=5).contains(&p.0) && (0..=5).contains(&p.1);
        match p.2 {
            0 if in_wall && p == (4, 3, 0) => Cell::Block(2),
            0 if in_wall => Cell::Block(1),
            _ => Cell::Air,
        }
    }
}
