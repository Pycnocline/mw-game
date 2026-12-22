//! 铸模数据表。加新铸件只需在 [`LAYOUTS`] 加行，规则和窗口都按表走。

use crate::grid::Cell;

/// 浇铸用的铜，物品标识。
pub const COPPER: &str = "copper_ingot";
/// 浇铸用的锡，物品标识。
pub const TIN: &str = "tin_ore";
/// 一炉最多放几份锡。
pub const MAX_TIN: u32 = 6;

/// 一个铸模。
#[derive(Debug)]
pub struct Mold {
    /// 铸成后得到的物品标识；`None` 表示只是整件的一部分。
    pub item: Option<&'static str>,
    /// 左上角。
    pub at: Cell,
    /// 形状，`#` 是要灌满的格。
    pub shape: &'static [&'static str],
}

impl Mold {
    /// 这一格是不是要灌满的格。
    pub fn has(&self, (x, y): Cell) -> bool {
        let (Some(dx), Some(dy)) = (x.checked_sub(self.at.0), y.checked_sub(self.at.1)) else {
            return false;
        };
        self.shape
            .get(usize::from(dy))
            .and_then(|r| r.as_bytes().get(usize::from(dx)))
            == Some(&b'#')
    }

    /// 要灌满几格。
    pub fn size(&self) -> u32 {
        let marks = self.shape.iter().flat_map(|r| r.bytes());
        marks.filter(|b| *b == b'#').count() as u32
    }
}

/// 一张砂床上同时浇的一套铸模。
#[derive(Debug)]
pub struct Layout {
    /// 语言文件里的名字后缀。
    pub key: &'static str,
    /// 每炉用几份铜。
    pub copper: u32,
    /// 一锅料能灌几格，槽也占料。
    pub pot: u32,
    /// 成色合适的锡含量，千分比，含两端。
    pub good: (u32, u32),
    /// 铸模。
    pub molds: &'static [Mold],
}

impl Layout {
    /// 这一格属于第几个铸模。
    pub fn mold_at(&self, cell: Cell) -> Option<usize> {
        self.molds.iter().position(|m| m.has(cell))
    }
}

/// 全部铸模。存档记的是位置，新的加在末尾。
pub const LAYOUTS: &[Layout] = &[
    Layout {
        key: "tools",
        copper: 8,
        pot: 84,
        good: (80, 140),
        molds: &[
            Mold {
                item: Some("bronze_axe"),
                at: (7, 1),
                shape: &[".###.", "#####", "#####", ".###."],
            },
            Mold {
                item: Some("bronze_pick"),
                at: (15, 2),
                shape: &["..####..", ".######.", "##....##"],
            },
            Mold {
                item: Some("bronze_shovel"),
                at: (10, 11),
                shape: &[".####", "#####", ".####"],
            },
        ],
    },
    Layout {
        key: "bell",
        copper: 12,
        pot: 100,
        good: (180, 240),
        molds: &[
            Mold {
                item: Some("bronze_bell"),
                at: (13, 2),
                shape: &[
                    "....####....",
                    "...######...",
                    "..########..",
                    "..##....##..",
                    "..##....##..",
                    "..##....##..",
                    "..##....##..",
                    ".###....###.",
                    "####....####",
                ],
            },
            Mold {
                item: None,
                at: (7, 12),
                shape: &["##", "##", "##"],
            },
        ],
    },
    // 八块锭，顶上一排、底下一排，每块要单独引一条短槽。
    Layout {
        key: "ingots",
        copper: 8,
        pot: 90,
        good: (80, 140),
        molds: &[
            ingot(4, 4),
            ingot(9, 4),
            ingot(14, 4),
            ingot(19, 4),
            ingot(4, 11),
            ingot(9, 11),
            ingot(14, 11),
            ingot(19, 11),
        ],
    },
];

/// 一块青铜锭的铸模。
const fn ingot(x: u8, y: u8) -> Mold {
    Mold {
        item: Some("ingot_bronze"),
        at: (x, y),
        shape: &["###", "###"],
    }
}
