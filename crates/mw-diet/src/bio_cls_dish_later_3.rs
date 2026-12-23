//! 菜肴（3/3，后续阶段）：沙拉、粥、面、派、糖点、蒸点、酿与煎鱼的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。水、盐、醋等调味与液体不计饱足与营养。全部为整数运算，
//! 同样输入得到同样结果。
#![deny(missing_docs)]

use crate::Category;

/// 本组菜肴用到的食材：标识、显示名、类别（`None` 表示不计营养类别）、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Option<Category>, u32)] = &[
    ("base:egg", "鸡蛋", Some(Category::MeatEgg), 2),
    ("base:fish_raw", "鲜鱼", Some(Category::MeatEgg), 2),
    ("base:flour_maize", "玉米粉", Some(Category::Grain), 2),
    ("base:flour_rice", "米粉", Some(Category::Grain), 2),
    ("base:flour_rye", "黑麦粉", Some(Category::Grain), 2),
    ("base:flour_wheat", "麦粉", Some(Category::Grain), 2),
    ("base:honey", "蜂蜜", None, 2),
    ("base:raw_meat", "肉", Some(Category::MeatEgg), 3),
    ("base:milk", "鲜奶", Some(Category::Dairy), 2),
    ("base:produce_barley", "大麦", Some(Category::Grain), 2),
    ("base:produce_bean", "豆", Some(Category::Produce), 2),
    ("base:berry", "浆果", Some(Category::Produce), 1),
    ("base:produce_maize", "玉米", Some(Category::Grain), 2),
    ("base:produce_melon", "甜瓜", Some(Category::Produce), 1),
    ("base:produce_potato", "薯", Some(Category::Produce), 2),
    ("base:produce_pumpkin", "南瓜", Some(Category::Produce), 2),
    ("base:produce_rice", "稻", Some(Category::Grain), 2),
    ("base:produce_tomato", "番茄", Some(Category::Produce), 1),
    ("base:sugar", "糖", None, 1),
    ("base:wild_fruit", "野果", Some(Category::Produce), 1),
];

/// 本组用到而共用工序表 `PROVIDES` 尚未列出的手工炊具：蒸笼提供“蒸”，冰盒提供“冻”。
pub const EXTRA_PROVIDES: &[(&str, &[&str])] = &[
    ("base:cookware_steamer", &["蒸"]),
    ("base:cookware_icebox", &["冻"]),
];

const C0: (&str, &[&str]) = ("沙拉", &["切"]);
const C1: (&str, &[&str]) = ("粥", &["煮"]);
const C2: (&str, &[&str]) = ("面", &["切", "煮"]);
const C3: (&str, &[&str]) = ("派", &["切", "烤"]);
const C4: (&str, &[&str]) = ("糖点", &["煮"]);
const C5: (&str, &[&str]) = ("蒸点", &["蒸"]);
const C6: (&str, &[&str]) = ("蒸点", &["切", "蒸"]);
const C7: (&str, &[&str]) = ("酿", &["发酵"]);
const C8: (&str, &[&str]) = ("煎", &["煎"]);

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_salad_bean_potato", "豆薯拌", C0, &[("base:produce_bean", 1), ("base:produce_potato", 1)], &[], false),
    r("base:dish_porridge_rice", "稻粥", C1, &[("base:produce_rice", 2)], &[], true),
    r("base:dish_porridge_rice_berry", "稻浆果粥", C1, &[("base:produce_rice", 2), ("base:berry", 1)], &[], true),
    r("base:dish_porridge_maize_milk", "玉米奶粥", C1, &[("base:produce_maize", 2), ("base:milk", 1)], &[], true),
    r("base:dish_porridge_barley", "大麦粥", C1, &[("base:produce_barley", 2)], &[], true),
    r("base:dish_noodle_wheat", "麦面", C2, &[("base:flour_wheat", 2)], &[], true),
    r("base:dish_noodle_wheat_egg", "蛋面", C2, &[("base:flour_wheat", 2), ("base:egg", 1)], &[], true),
    r("base:dish_noodle_wheat_meat", "肉面", C2, &[("base:flour_wheat", 2), ("base:raw_meat", 1)], &[], true),
    r("base:dish_noodle_rye_tomato", "番茄黑麦面", C2, &[("base:flour_rye", 2), ("base:produce_tomato", 1)], &[], true),
    r("base:dish_pie_wheat_berry", "浆果派", C3, &[("base:flour_wheat", 2), ("base:berry", 2)], &[], false),
    r("base:dish_pie_wheat_pumpkin", "南瓜派", C3, &[("base:flour_wheat", 2), ("base:produce_pumpkin", 2)], &[], false),
    r("base:dish_pie_wheat_fruit", "野果派", C3, &[("base:flour_wheat", 2), ("base:wild_fruit", 2)], &[], false),
    r("base:dish_pie_maize_pumpkin", "玉米南瓜派", C3, &[("base:flour_maize", 2), ("base:produce_pumpkin", 2)], &[], false),
    r("base:dish_sweet_berry", "浆果蜜饯", C4, &[("base:sugar", 1), ("base:berry", 1)], &[], false),
    r("base:dish_sweet_melon", "甜瓜蜜饯", C4, &[("base:sugar", 1), ("base:produce_melon", 1)], &[], false),
    r("base:dish_sweet_pumpkin", "南瓜糖", C4, &[("base:sugar", 1), ("base:produce_pumpkin", 1)], &[], false),
    r("base:dish_sweet_fruit", "野果糖", C4, &[("base:sugar", 1), ("base:wild_fruit", 1)], &[], false),
    r("base:dish_steam_wheat", "馒头", C5, &[("base:flour_wheat", 2)], &[], false),
    r("base:dish_steam_wheat_meat", "肉包", C6, &[("base:flour_wheat", 2), ("base:raw_meat", 1)], &[], false),
    r("base:dish_steam_rice_bean", "豆沙团", C6, &[("base:flour_rice", 2), ("base:produce_bean", 1)], &[], false),
    r("base:dish_brew_honey", "蜜酒", C7, &[("base:honey", 1)], &[], true),
    r("base:dish_brew_berry", "果酒", C7, &[("base:berry", 2)], &[], false),
    r("base:dish_brew_barley", "麦酒", C7, &[("base:produce_barley", 2)], &[], false),
    r("base:dish_fry_fish", "煎鱼", C8, &[("base:fish_raw", 1)], &[], false),
    r("base:dish_fry_fish_tomato", "番茄煎鱼", C8, &[("base:fish_raw", 1), ("base:produce_tomato", 1)], &[], false),
];

cls_dish_book!();
