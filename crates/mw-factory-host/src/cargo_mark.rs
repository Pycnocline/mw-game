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

/// 常见材料按本色画，名字里带前面这些词的就算；靠前的优先。
const NATURAL: [(&str, u32); 12] = [
    ("coal", 0x35353a),
    ("copper", 0xd97b4a),
    ("iron", 0xd6d6de),
    ("tin", 0xb9ccd6),
    ("gold", 0xf0c434),
    ("cobble", 0xb8ad97),
    ("stone", 0xaca89c),
    ("gravel", 0x8f877d),
    ("sand", 0xddcc8e),
    ("dirt", 0x7d5434),
    ("plank", 0xb98a55),
    ("log", 0x7a5a36),
];

/// 物品名到颜色。常见材料用本色，其余按 FNV-1a 取模，换物品表顺序也不变。
pub fn item_color(key: &str) -> u32 {
    // 按下划线分词比较，"tin" 不会认到 "tiny" 上。
    let natural = NATURAL
        .iter()
        .find(|(word, _)| key.split('_').any(|part| part == *word));
    if let Some(&(_, color)) = natural {
        return color;
    }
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
