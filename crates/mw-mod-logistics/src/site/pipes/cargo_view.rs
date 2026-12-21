//! 画面用：管里所有在途货的位置，普通物品管和传输节点的合在一起。

use super::*;
use mw_logistics::view::place;

/// 一包在途货在某格管里的位置，纯整数，客户端自己换算成坐标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoPlace {
    /// 货所在的管格。
    pub cell: [i32; 3],
    /// 来的一侧相邻格；`None` 表示入口。
    pub from: Option<[i32; 3]>,
    /// 去的一侧相邻格；`None` 表示出口。
    pub to: Option<[i32; 3]>,
    /// 在这一格里走了千分之几。
    pub permille: u32,
    /// 每秒往前走多少千分。
    pub rate: u32,
    /// 物品编号。
    pub item: u32,
    /// 件数。
    pub count: u32,
}

fn arr(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

impl Pipes {
    /// 现在所有在途货的位置：直链上的按线分段算，节点的按到站时间算。
    pub fn cargo_places(&self, now_ms: u64) -> Vec<CargoPlace> {
        let links = self.links.read().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for (run, link) in self.runs.iter().zip(&links.items) {
            let route: Vec<[i32; 3]> = run.chain.cells.iter().copied().map(arr).collect();
            out.extend(place(&link.line, &route).into_iter().map(|p| CargoPlace {
                cell: p.cell,
                from: p.from,
                to: p.to,
                permille: p.permille,
                rate: 1_000_000 / p.service_ms.max(1),
                item: p.stack.item,
                count: p.stack.count,
            }));
        }
        let mut moving = self.node_cargo(now_ms);
        moving.extend(self.route_cargo(now_ms));
        out.extend(moving.into_iter().map(|c| CargoPlace {
            cell: arr(c.at),
            from: Some(arr(c.from)),
            to: Some(arr(c.to)),
            permille: c.permille,
            rate: 1_000_000 / c.cell_ms.max(1),
            item: c.stack.item,
            count: c.stack.count,
        }));
        out
    }
}
