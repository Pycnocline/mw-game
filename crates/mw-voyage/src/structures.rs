//! 外域的钻机和货运发射台怎么搭。两样都是部件搭成的结构，不区分朝向。
//!
//! 钻机立在露头上：露头正上方是钻头，钻头四面各一根撑脚，上面两节钻杆。
//! 发射台：3×3 的坪，正中是货运控制台，四角三节导轨，控制台上方是货舱。

use crate::capsule::PAD;

/// 钻头，装在露头正上方。
pub const DRILL: &str = "base:voyage_drill";
/// 钻杆。
pub const MAST: &str = "base:voyage_mast";
/// 撑脚。
pub const STRUT: &str = "base:voyage_strut";
/// 货运控制台：右键清点钻机、查看发货。
pub const CARGO_CONSOLE: &str = "base:voyage_cargo_console";
/// 发射导轨。
pub const RAIL: &str = "base:voyage_rail";
/// 货舱。
pub const POD: &str = "base:voyage_pod";

/// 清点钻机时，从货运控制台水平和垂直各找多远，格。
pub const REACH: i32 = 12;

/// 钻机部件相对露头的位置。
pub fn drill_layout() -> Vec<([i32; 3], &'static str)> {
    let mut parts = vec![([0, 1, 0], DRILL), ([0, 2, 0], MAST), ([0, 3, 0], MAST)];
    parts.extend([[1, 1, 0], [-1, 1, 0], [0, 1, 1], [0, 1, -1]].map(|at| (at, STRUT)));
    parts
}

/// 发射台部件相对货运控制台的位置。
pub fn port_layout() -> Vec<([i32; 3], &'static str)> {
    let mut parts = Vec::new();
    for x in -1..=1 {
        for z in -1..=1 {
            parts.push(([x, -1, z], PAD));
        }
    }
    for x in [-1, 1] {
        for z in [-1, 1] {
            parts.extend((0..3).map(|y| ([x, y, z], RAIL)));
        }
    }
    parts.push(([0, 1, 0], POD));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_never_put_two_parts_in_one_cell() {
        for parts in [drill_layout(), port_layout()] {
            let cells: std::collections::BTreeSet<_> = parts.iter().map(|p| p.0).collect();
            assert_eq!(cells.len(), parts.len());
            assert!(!cells.contains(&[0, 0, 0]), "中心留给露头或控制台");
        }
        assert_eq!(drill_layout().len(), 7);
        assert_eq!(port_layout().len(), 9 + 12 + 1);
    }
}
