//! 园艺与菜肴（3/4）：各谷粉饼与果汁饮的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。全部为整数运算，同样输入得到同样结果。
#![deny(missing_docs)]

use crate::Category;

/// 本组菜肴用到的食材：标识、显示名、类别、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Category, u32)] = &[
    ("base:egg", "鸡蛋", Category::MeatEgg, 2),
    ("base:flour_maize", "玉米粉", Category::Grain, 2),
    ("base:flour_rice", "稻米粉", Category::Grain, 2),
    ("base:flour_rye", "黑麦粉", Category::Grain, 2),
    ("base:flour_wheat", "麦粉", Category::Grain, 2),
    ("base:milk", "鲜奶", Category::Dairy, 2),
    ("base:berry", "浆果", Category::Produce, 1),
    ("base:produce_carrot", "胡萝卜", Category::Produce, 1),
    ("base:produce_melon", "甜瓜", Category::Produce, 1),
    ("base:produce_pumpkin", "南瓜", Category::Produce, 2),
    ("base:produce_tomato", "番茄", Category::Produce, 1),
];

const BAKE: (&str, &[&str]) = ("饼", &["烤"]);
const DRINK: (&str, &[&str]) = ("饮", &["榨"]);

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_bake_wheat_pumpkin", "南瓜饼", BAKE, &[("base:flour_wheat", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_wheat_carrot", "胡萝卜饼", BAKE, &[("base:flour_wheat", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_wheat_milk", "鲜奶饼", BAKE, &[("base:flour_wheat", 2), ("base:milk", 1)]),
    r("base:dish_bake_wheat_egg", "鸡蛋饼", BAKE, &[("base:flour_wheat", 2), ("base:egg", 1)]),
    r("base:dish_bake_rye", "黑麦烤饼", BAKE, &[("base:flour_rye", 2)]),
    r("base:dish_bake_rye_berry", "黑麦浆果饼", BAKE, &[("base:flour_rye", 2), ("base:berry", 1)]),
    r("base:dish_bake_rye_pumpkin", "黑麦南瓜饼", BAKE, &[("base:flour_rye", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_rye_carrot", "黑麦胡萝卜饼", BAKE, &[("base:flour_rye", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_rye_milk", "黑麦鲜奶饼", BAKE, &[("base:flour_rye", 2), ("base:milk", 1)]),
    r("base:dish_bake_rye_egg", "黑麦鸡蛋饼", BAKE, &[("base:flour_rye", 2), ("base:egg", 1)]),
    r("base:dish_bake_rice", "稻米烤饼", BAKE, &[("base:flour_rice", 2)]),
    r("base:dish_bake_rice_berry", "稻米浆果饼", BAKE, &[("base:flour_rice", 2), ("base:berry", 1)]),
    r("base:dish_bake_rice_pumpkin", "稻米南瓜饼", BAKE, &[("base:flour_rice", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_rice_carrot", "稻米胡萝卜饼", BAKE, &[("base:flour_rice", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_rice_milk", "稻米鲜奶饼", BAKE, &[("base:flour_rice", 2), ("base:milk", 1)]),
    r("base:dish_bake_rice_egg", "稻米鸡蛋饼", BAKE, &[("base:flour_rice", 2), ("base:egg", 1)]),
    r("base:dish_bake_maize", "玉米烤饼", BAKE, &[("base:flour_maize", 2)]),
    r("base:dish_bake_maize_berry", "玉米浆果饼", BAKE, &[("base:flour_maize", 2), ("base:berry", 1)]),
    r("base:dish_bake_maize_pumpkin", "玉米南瓜饼", BAKE, &[("base:flour_maize", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_maize_carrot", "玉米胡萝卜饼", BAKE, &[("base:flour_maize", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_maize_milk", "玉米鲜奶饼", BAKE, &[("base:flour_maize", 2), ("base:milk", 1)]),
    r("base:dish_bake_maize_egg", "玉米鸡蛋饼", BAKE, &[("base:flour_maize", 2), ("base:egg", 1)]),
    r("base:dish_drink_berry", "浆果饮", DRINK, &[("base:berry", 2)]),
    r("base:dish_drink_berry_milk", "浆果奶饮", DRINK, &[("base:berry", 2), ("base:milk", 1)]),
    r("base:dish_drink_melon", "甜瓜饮", DRINK, &[("base:produce_melon", 2)]),
    r("base:dish_drink_melon_milk", "甜瓜奶饮", DRINK, &[("base:produce_melon", 2), ("base:milk", 1)]),
    r("base:dish_drink_tomato", "番茄饮", DRINK, &[("base:produce_tomato", 2)]),
    r("base:dish_drink_tomato_milk", "番茄奶饮", DRINK, &[("base:produce_tomato", 2), ("base:milk", 1)]),
    r("base:dish_drink_carrot", "胡萝卜饮", DRINK, &[("base:produce_carrot", 2)]),
    r("base:dish_drink_carrot_milk", "胡萝卜奶饮", DRINK, &[("base:produce_carrot", 2), ("base:milk", 1)]),
];

garden_dish_book!();
