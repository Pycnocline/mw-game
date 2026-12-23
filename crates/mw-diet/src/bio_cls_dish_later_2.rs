//! 菜肴（2/3，后续阶段）：串、夹饼、薄饼、饭、煎豆腐、沙拉、酿、汤、糖点与笋包的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。水、盐、醋等调味与液体不计饱足与营养。全部为整数运算，
//! 同样输入得到同样结果。
#![deny(missing_docs)]

use crate::Category;

/// 本组菜肴用到的食材：标识、显示名、类别（`None` 表示不计营养类别）、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Option<Category>, u32)] = &[
    ("base:cheese", "奶酪", Some(Category::Dairy), 3),
    ("base:citrus", "柑橘", Some(Category::Produce), 1),
    ("base:dried_grape", "葡萄干", Some(Category::Produce), 1),
    ("base:egg", "鸡蛋", Some(Category::MeatEgg), 2),
    ("base:fish_raw", "鲜鱼", Some(Category::MeatEgg), 2),
    ("base:flour_wheat", "麦粉", Some(Category::Grain), 2),
    ("base:raw_meat", "生肉", Some(Category::MeatEgg), 3),
    ("base:nut", "坚果", Some(Category::Produce), 2),
    ("base:produce_bamboo", "竹笋", Some(Category::Produce), 1),
    ("base:produce_barley", "大麦", Some(Category::Grain), 2),
    ("base:produce_bean", "豆", Some(Category::Produce), 2),
    ("base:berry", "浆果", Some(Category::Produce), 1),
    ("base:produce_cabbage", "甘蓝", Some(Category::Produce), 1),
    (
        "base:produce_cactus",
        "仙人掌果",
        Some(Category::Produce),
        1,
    ),
    ("base:produce_carrot", "胡萝卜", Some(Category::Produce), 1),
    ("base:produce_chili", "辣椒", Some(Category::Produce), 1),
    ("base:produce_grape", "葡萄", Some(Category::Produce), 1),
    ("base:produce_hops", "啤酒花", None, 0),
    ("base:produce_leek", "葱", Some(Category::Produce), 1),
    ("base:produce_potato", "薯", Some(Category::Produce), 2),
    ("base:produce_pumpkin", "南瓜", Some(Category::Produce), 2),
    ("base:produce_rice", "稻", Some(Category::Grain), 2),
    ("base:produce_shroom", "菇", Some(Category::Produce), 1),
    ("base:produce_tomato", "番茄", Some(Category::Produce), 1),
    ("base:sugar", "糖", None, 1),
    ("base:tofu", "豆腐", Some(Category::PlantProtein), 2),
    ("base:wild_fruit", "野果", Some(Category::Produce), 1),
];

/// 本组用到而共用工序表 `PROVIDES` 尚未列出的手工炊具：蒸笼提供“蒸”，冰盒提供“冻”。
pub const EXTRA_PROVIDES: &[(&str, &[&str])] = &[
    ("base:cookware_steamer", &["蒸"]),
    ("base:cookware_icebox", &["冻"]),
];

const C0: (&str, &[&str]) = ("串", &["切", "烤"]);
const C1: (&str, &[&str]) = ("夹", &["切", "煎", "烤"]);
const C2: (&str, &[&str]) = ("薄饼", &["切", "烤"]);
const C3: (&str, &[&str]) = ("饭", &["煮", "煎"]);
const C4: (&str, &[&str]) = ("煎", &["煎"]);
const C5: (&str, &[&str]) = ("沙拉", &["切"]);
const C6: (&str, &[&str]) = ("酿", &["发酵"]);
const C7: (&str, &[&str]) = ("汤", &["切", "煮"]);
const C8: (&str, &[&str]) = ("糖点", &["煮"]);
const C9: (&str, &[&str]) = ("蒸点", &["切", "蒸"]);

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_skewer_tofu_leek", "葱豆腐串", C0, &[("base:tofu", 1), ("base:produce_leek", 1)], &[], false),
    r("base:dish_burger_meat", "肉夹饼", C1, &[("base:flour_wheat", 2), ("base:raw_meat", 1), ("base:produce_cabbage", 1)], &[], false),
    r("base:dish_burger_egg", "蛋夹饼", C1, &[("base:flour_wheat", 2), ("base:egg", 1), ("base:produce_cabbage", 1)], &[], false),
    r("base:dish_burger_meat_cheese", "奶酪肉夹饼", C1, &[("base:flour_wheat", 2), ("base:raw_meat", 1), ("base:produce_cabbage", 1), ("base:cheese", 1)], &[], false),
    r("base:dish_burger_tofu", "豆腐夹饼", C1, &[("base:flour_wheat", 2), ("base:tofu", 1), ("base:produce_cabbage", 1)], &[], false),
    r("base:dish_flatbread_cheese", "奶酪薄饼", C2, &[("base:flour_wheat", 2), ("base:produce_tomato", 1), ("base:cheese", 1)], &[], false),
    r("base:dish_flatbread_meat", "肉薄饼", C2, &[("base:flour_wheat", 2), ("base:produce_tomato", 1), ("base:cheese", 1), ("base:raw_meat", 1)], &[], false),
    r("base:dish_flatbread_shroom", "菇薄饼", C2, &[("base:flour_wheat", 2), ("base:produce_tomato", 1), ("base:cheese", 1), ("base:produce_shroom", 1)], &[], false),
    r("base:dish_rice_egg_leek", "蛋葱炒饭", C3, &[("base:produce_rice", 2), ("base:egg", 1), ("base:produce_leek", 1)], &[], false),
    r("base:dish_rice_meat", "肉炒饭", C3, &[("base:produce_rice", 2), ("base:raw_meat", 1)], &[], false),
    r("base:dish_rice_bean", "豆饭", C3, &[("base:produce_rice", 2), ("base:produce_bean", 1)], &[], false),
    r("base:dish_rice_fish", "鱼饭", C3, &[("base:produce_rice", 2), ("base:fish_raw", 1)], &[], false),
    r("base:dish_fry_tofu", "煎豆腐", C4, &[("base:tofu", 1)], &[], false),
    r("base:dish_fry_tofu_chili", "辣椒煎豆腐", C4, &[("base:tofu", 1), ("base:produce_chili", 1)], &[], false),
    r("base:dish_salad_berry_fruit", "果拼", C5, &[("base:berry", 1), ("base:wild_fruit", 1)], &[], false),
    r("base:dish_salad_citrus_nut", "柑橘坚果拌", C5, &[("base:citrus", 1), ("base:nut", 1)], &[], false),
    r("base:dish_brew_grape", "葡萄酒", C6, &[("base:produce_grape", 2)], &[], false),
    r("base:dish_brew_hops", "酒花麦酒", C6, &[("base:produce_barley", 2), ("base:produce_hops", 1)], &[], false),
    r("base:dish_soup_bamboo", "竹笋汤", C7, &[("base:produce_bamboo", 2)], &[], true),
    r("base:dish_soup_cactus", "仙人掌汤", C7, &[("base:produce_cactus", 2)], &[], true),
    r("base:dish_sweet_grape", "葡萄蜜饯", C8, &[("base:sugar", 1), ("base:dried_grape", 1)], &[], false),
    r("base:dish_sweet_citrus", "柑橘蜜饯", C8, &[("base:sugar", 1), ("base:citrus", 1)], &[], false),
    r("base:dish_sweet_nut", "坚果糖", C8, &[("base:sugar", 1), ("base:nut", 1)], &[], false),
    r("base:dish_steam_wheat_bamboo", "笋包", C9, &[("base:flour_wheat", 2), ("base:produce_bamboo", 1)], &[], false),
    r("base:dish_soup_pumpkin", "南瓜汤", C7, &[("base:produce_pumpkin", 2)], &[], true),
    r("base:dish_soup_potato", "薯汤", C7, &[("base:produce_potato", 2)], &[], true),
    r("base:dish_soup_tomato", "番茄汤", C7, &[("base:produce_tomato", 2)], &[], true),
    r("base:dish_soup_shroom", "菇汤", C7, &[("base:produce_shroom", 2)], &[], true),
    r("base:dish_salad_tomato_cabbage", "番茄甘蓝拌", C5, &[("base:produce_tomato", 1), ("base:produce_cabbage", 1)], &[], false),
    r("base:dish_salad_carrot_leek", "胡萝卜葱拌", C5, &[("base:produce_carrot", 1), ("base:produce_leek", 1)], &[], false),
];

cls_dish_book!();
