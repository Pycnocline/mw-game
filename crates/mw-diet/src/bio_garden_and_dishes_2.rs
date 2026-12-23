//! 园艺与菜肴（2/4）：炖菜与煎菜、麦粉饼的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。全部为整数运算，同样输入得到同样结果。
#![deny(missing_docs)]

use crate::Category;

/// 本组菜肴用到的食材：标识、显示名、类别、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Category, u32)] = &[
    ("base:egg", "鸡蛋", Category::MeatEgg, 2),
    ("base:flour_wheat", "麦粉", Category::Grain, 2),
    ("base:raw_meat", "肉", Category::MeatEgg, 3),
    ("base:produce_bean", "豆", Category::Produce, 2),
    ("base:berry", "浆果", Category::Produce, 1),
    ("base:produce_cabbage", "甘蓝", Category::Produce, 1),
    ("base:produce_carrot", "胡萝卜", Category::Produce, 1),
    ("base:produce_chili", "辣椒", Category::Produce, 1),
    ("base:produce_melon", "甜瓜", Category::Produce, 1),
    ("base:produce_potato", "薯", Category::Produce, 2),
    ("base:produce_pumpkin", "南瓜", Category::Produce, 2),
    ("base:produce_tomato", "番茄", Category::Produce, 1),
];

const STEW: (&str, &[&str]) = ("炖", &["切", "煮"]);
const FRY: (&str, &[&str]) = ("煎", &["煎"]);
const BAKE: (&str, &[&str]) = ("饼", &["烤"]);

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_stew_berry_meat", "浆果炖肉", STEW, &[("base:berry", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_berry_egg", "浆果炖鸡蛋", STEW, &[("base:berry", 2), ("base:egg", 1)]),
    r("base:dish_stew_carrot_meat", "胡萝卜炖肉", STEW, &[("base:produce_carrot", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_carrot_egg", "胡萝卜炖鸡蛋", STEW, &[("base:produce_carrot", 2), ("base:egg", 1)]),
    r("base:dish_stew_cabbage_meat", "甘蓝炖肉", STEW, &[("base:produce_cabbage", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_cabbage_egg", "甘蓝炖鸡蛋", STEW, &[("base:produce_cabbage", 2), ("base:egg", 1)]),
    r("base:dish_stew_potato_meat", "薯炖肉", STEW, &[("base:produce_potato", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_potato_egg", "薯炖鸡蛋", STEW, &[("base:produce_potato", 2), ("base:egg", 1)]),
    r("base:dish_stew_bean_meat", "豆炖肉", STEW, &[("base:produce_bean", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_bean_egg", "豆炖鸡蛋", STEW, &[("base:produce_bean", 2), ("base:egg", 1)]),
    r("base:dish_stew_pumpkin_meat", "南瓜炖肉", STEW, &[("base:produce_pumpkin", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_pumpkin_egg", "南瓜炖鸡蛋", STEW, &[("base:produce_pumpkin", 2), ("base:egg", 1)]),
    r("base:dish_stew_tomato_meat", "番茄炖肉", STEW, &[("base:produce_tomato", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_tomato_egg", "番茄炖鸡蛋", STEW, &[("base:produce_tomato", 2), ("base:egg", 1)]),
    r("base:dish_stew_chili_meat", "辣椒炖肉", STEW, &[("base:produce_chili", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_chili_egg", "辣椒炖鸡蛋", STEW, &[("base:produce_chili", 2), ("base:egg", 1)]),
    r("base:dish_stew_melon_meat", "甜瓜炖肉", STEW, &[("base:produce_melon", 2), ("base:raw_meat", 1)]),
    r("base:dish_stew_melon_egg", "甜瓜炖鸡蛋", STEW, &[("base:produce_melon", 2), ("base:egg", 1)]),
    r("base:dish_fry_meat", "煎肉", FRY, &[("base:raw_meat", 1)]),
    r("base:dish_fry_egg", "煎鸡蛋", FRY, &[("base:egg", 1)]),
    r("base:dish_fry_tomato_meat", "番茄煎肉", FRY, &[("base:raw_meat", 1), ("base:produce_tomato", 1)]),
    r("base:dish_fry_tomato_egg", "番茄煎鸡蛋", FRY, &[("base:egg", 1), ("base:produce_tomato", 1)]),
    r("base:dish_fry_chili_meat", "辣椒煎肉", FRY, &[("base:raw_meat", 1), ("base:produce_chili", 1)]),
    r("base:dish_fry_chili_egg", "辣椒煎鸡蛋", FRY, &[("base:egg", 1), ("base:produce_chili", 1)]),
    r("base:dish_fry_bean_meat", "豆煎肉", FRY, &[("base:raw_meat", 1), ("base:produce_bean", 1)]),
    r("base:dish_fry_bean_egg", "豆煎鸡蛋", FRY, &[("base:egg", 1), ("base:produce_bean", 1)]),
    r("base:dish_fry_potato_meat", "薯煎肉", FRY, &[("base:raw_meat", 1), ("base:produce_potato", 1)]),
    r("base:dish_fry_potato_egg", "薯煎鸡蛋", FRY, &[("base:egg", 1), ("base:produce_potato", 1)]),
    r("base:dish_bake_wheat", "烤饼", BAKE, &[("base:flour_wheat", 2)]),
    r("base:dish_bake_wheat_berry", "浆果饼", BAKE, &[("base:flour_wheat", 2), ("base:berry", 1)]),
];

garden_dish_book!();
