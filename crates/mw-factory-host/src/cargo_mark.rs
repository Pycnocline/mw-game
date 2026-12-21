//! 管里在途货的画面数据：纯整数位置加按物品名定的颜色。
//!
//! 单机直接读本机工厂线，联机由服务端算好经 `MWG1` 查询回给客户端，两边同一个结构。

use crate::industry::Industry;

/// 一包在途货在某格管里的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoMark {
    /// 货所在的管格。
    pub cell: [i32; 3],
    /// 来的一侧相邻格；`None` 表示入口。
    pub from: Option<[i32; 3]>,
    /// 去的一侧相邻格；`None` 表示出口。
    pub to: Option<[i32; 3]>,
    /// 在这一格里走了千分之几。
    pub permille: u32,
    /// 每秒往前走多少千分，联机客户端据此在两次回复之间插值。
    pub rate: u32,
    /// 件数。
    pub count: u32,
    /// 物品名定的颜色（0xRRGGBB），同一种物品永远同一个颜色。
    pub color: u32,
}

const PALETTE: [u32; 8] = [
    0xe8c547, 0x6bb8e8, 0xe87a6b, 0x7fd68a, 0xc58be8, 0xe8a24a, 0xd9d9d9, 0x5fd6c9,
];

/// 物品名到颜色，FNV-1a 取模，换物品表顺序也不变。
pub fn item_color(key: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in key.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    PALETTE[(h % PALETTE.len() as u32) as usize]
}

impl Industry {
    /// 管里所有在途货现在的位置和颜色，画面读。
    pub fn pipe_cargo_marks(&self) -> Vec<CargoMark> {
        let items = self.items();
        self.pipe_cargo()
            .into_iter()
            .map(|p| CargoMark {
                cell: p.cell,
                from: p.from,
                to: p.to,
                permille: p.permille,
                rate: p.rate,
                count: p.count,
                color: if (p.item as usize) < items.len() {
                    item_color(&items.get(mw_items::ItemId(p.item)).key)
                } else {
                    PALETTE[6]
                },
            })
            .collect()
    }
}
