//! 园艺与菜肴（4/4）：南瓜饮、酱类的配方、炊具工序与饱足计算，以及装饰方块。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。全部为整数运算，同样输入得到同样结果。
#![deny(missing_docs)]

use crate::Category;

/// 本组菜肴用到的食材：标识、显示名、类别、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Category, u32)] = &[
    ("base:milk", "鲜奶", Category::Dairy, 2),
    ("base:produce_bean", "豆", Category::Produce, 2),
    ("base:berry", "浆果", Category::Produce, 1),
    ("base:produce_cabbage", "甘蓝", Category::Produce, 1),
    ("base:produce_carrot", "胡萝卜", Category::Produce, 1),
    ("base:produce_chili", "辣椒", Category::Produce, 1),
    ("base:produce_melon", "甜瓜", Category::Produce, 1),
    ("base:produce_pumpkin", "南瓜", Category::Produce, 2),
    ("base:produce_tomato", "番茄", Category::Produce, 1),
];

const DRINK: (&str, &[&str]) = ("饮", &["榨"]);
const PASTE: (&str, &[&str]) = ("酱", &["切", "发酵"]);

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_drink_pumpkin", "南瓜饮", DRINK, &[("base:produce_pumpkin", 2)]),
    r("base:dish_drink_pumpkin_milk", "南瓜奶饮", DRINK, &[("base:produce_pumpkin", 2), ("base:milk", 1)]),
    r("base:dish_paste_berry", "浆果酱", PASTE, &[("base:berry", 2)]),
    r("base:dish_paste_tomato", "番茄酱", PASTE, &[("base:produce_tomato", 2)]),
    r("base:dish_paste_chili", "辣椒酱", PASTE, &[("base:produce_chili", 2)]),
    r("base:dish_paste_carrot", "胡萝卜酱", PASTE, &[("base:produce_carrot", 2)]),
    r("base:dish_paste_cabbage", "甘蓝酱", PASTE, &[("base:produce_cabbage", 2)]),
    r("base:dish_paste_pumpkin", "南瓜酱", PASTE, &[("base:produce_pumpkin", 2)]),
    r("base:dish_paste_melon", "甜瓜酱", PASTE, &[("base:produce_melon", 2)]),
    r("base:dish_paste_bean", "豆酱", PASTE, &[("base:produce_bean", 2)]),
];

garden_dish_book!();

/// 纯装饰方块，没有任何功能。
pub const DECOR_BLOCKS: &[&str] = &["base:grain_bin", "base:scarecrow"];
