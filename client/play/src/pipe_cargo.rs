//! 管里在途货的画面数据：单机读本机工厂线，联机读服务端回给客户端的位置。
//!
//! 只给纯整数位置和按物品名定的颜色，画成什么样由桌面客户端决定。

use crate::game::VoxelGame;

/// 一包在途货在某格管里的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipeCargo {
    /// 货所在的管格。
    pub cell: [i32; 3],
    /// 来的一侧相邻格；`None` 表示入口。
    pub from: Option<[i32; 3]>,
    /// 去的一侧相邻格；`None` 表示出口。
    pub to: Option<[i32; 3]>,
    /// 在这一格里走了千分之几。
    pub permille: u32,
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

impl VoxelGame {
    /// 现在管里所有在途货。没有工厂线（或联机且服务端没回）时为空。
    #[cfg(feature = "factory")]
    pub fn pipe_cargo(&mut self) -> Vec<PipeCargo> {
        let Some(industry) = self.industry() else {
            return Vec::new();
        };
        let places = industry.pipe_cargo();
        let items = industry.items();
        places
            .into_iter()
            .map(|p| PipeCargo {
                cell: p.cell,
                from: p.from,
                to: p.to,
                permille: p.permille,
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
