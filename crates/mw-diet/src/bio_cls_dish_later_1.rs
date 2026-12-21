//! 菜肴（1/3，后续阶段）：饮品、蛋糕、饼干、冻点、腌菜、炒菜与串烤的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。水、盐、醋等调味与液体不计饱足与营养。全部为整数运算，
//! 同样输入得到同样结果。
#![deny(missing_docs)]

use crate::{
    compose, Category, ComposeError, Dish, DishTemplate, Fill, Ingredient, Slot, PROVIDES,
};
use std::collections::BTreeSet;

/// 一道菜的登记配方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// 菜肴物品标识。
    pub id: &'static str,
    /// 菜肴显示名。
    pub name: &'static str,
    /// 做法，如“冲”“蛋糕”“串”。
    pub craft: &'static str,
    /// 所需工序，按先后排列。
    pub processes: &'static [&'static str],
    /// 食材标识与份数。
    pub parts: &'static [(&'static str, u8)],
    /// 可选配料标识与最多份数；不加也能做，加了只改变食谱图鉴里的记法。
    pub optional: &'static [(&'static str, u8)],
    /// 是否还要加水；水不计饱足与营养，水量待设计。
    pub water: bool,
}

/// 本组菜肴用到的食材：标识、显示名、类别（`None` 表示不计营养类别）、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Option<Category>, u32)] = &[
    ("base:butter", "黄油", Some(Category::Dairy), 1),
    ("base:cheese", "奶酪", Some(Category::Dairy), 3),
    ("base:chocolate", "巧克力", None, 1),
    ("base:citrus", "柑橘", Some(Category::Produce), 1),
    ("base:cocoa_powder", "可可粉", None, 0),
    ("base:coffee_ground", "咖啡粉", None, 0),
    ("base:cream", "奶油", Some(Category::Dairy), 2),
    ("base:egg", "鸡蛋", Some(Category::MeatEgg), 2),
    ("base:fish_raw", "鲜鱼", Some(Category::MeatEgg), 2),
    ("base:flour_barley", "大麦粉", Some(Category::Grain), 2),
    ("base:flour_wheat", "麦粉", Some(Category::Grain), 2),
    ("base:ice_shard", "冰屑", None, 0),
    ("base:meat_raw", "生肉", Some(Category::MeatEgg), 3),
    ("base:milk", "鲜奶", Some(Category::Dairy), 2),
    ("base:nut", "坚果", Some(Category::Produce), 2),
    ("base:produce_bean", "豆", Some(Category::Produce), 2),
    ("base:produce_berry", "浆果", Some(Category::Produce), 1),
    ("base:produce_cabbage", "甘蓝", Some(Category::Produce), 1),
    ("base:produce_carrot", "胡萝卜", Some(Category::Produce), 1),
    ("base:produce_chili", "辣椒", Some(Category::Produce), 1),
    ("base:produce_cucumber", "黄瓜", Some(Category::Produce), 1),
    ("base:produce_leek", "葱", Some(Category::Produce), 1),
    ("base:produce_shroom", "菇", Some(Category::Produce), 1),
    ("base:produce_tomato", "番茄", Some(Category::Produce), 1),
    ("base:salt", "盐", None, 0),
    ("base:sugar", "糖", None, 1),
    ("base:tea_dried", "干茶叶", None, 0),
    ("base:tofu", "豆腐", Some(Category::PlantProtein), 2),
    ("base:vinegar", "醋", None, 0),
];

/// 本组用到而共用工序表 `PROVIDES` 尚未列出的手工炊具：蒸笼提供“蒸”，冰盒提供“冻”。
pub const EXTRA_PROVIDES: &[(&str, &[&str])] = &[
    ("base:cookware_steamer", &["蒸"]),
    ("base:cookware_icebox", &["冻"]),
];

const C0: (&str, &[&str]) = ("冲", &["煮"]);
const C1: (&str, &[&str]) = ("蛋糕", &["烤"]);
const C2: (&str, &[&str]) = ("饼干", &["烤"]);
const C3: (&str, &[&str]) = ("冻", &["冻"]);
const C4: (&str, &[&str]) = ("腌", &["切", "发酵"]);
const C5: (&str, &[&str]) = ("炒", &["切", "煎"]);
const C6: (&str, &[&str]) = ("串", &["切", "烤"]);

#[allow(clippy::too_many_arguments)]
const fn r(
    id: &'static str,
    name: &'static str,
    craft: (&'static str, &'static [&'static str]),
    parts: &'static [(&'static str, u8)],
    optional: &'static [(&'static str, u8)],
    water: bool,
) -> Recipe {
    Recipe {
        id,
        name,
        craft: craft.0,
        processes: craft.1,
        parts,
        optional,
        water,
    }
}

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_infuse_tea", "茶", C0, &[("base:tea_dried", 1)], &[], true),
    r("base:dish_infuse_tea_milk", "奶茶", C0, &[("base:tea_dried", 1), ("base:milk", 1)], &[], true),
    r("base:dish_infuse_coffee", "咖啡", C0, &[("base:coffee_ground", 1)], &[], true),
    r("base:dish_infuse_coffee_milk", "奶咖", C0, &[("base:coffee_ground", 1), ("base:milk", 1)], &[], true),
    r("base:dish_infuse_coffee_sweet", "甜咖啡", C0, &[("base:coffee_ground", 1), ("base:sugar", 1)], &[], true),
    r("base:dish_infuse_cocoa", "热可可", C0, &[("base:cocoa_powder", 1), ("base:milk", 1), ("base:sugar", 1)], &[], false),
    r("base:dish_cake_plain", "蛋糕", C1, &[("base:flour_wheat", 2), ("base:sugar", 1), ("base:egg", 1), ("base:butter", 1)], &[], false),
    r("base:dish_cake_berry", "浆果蛋糕", C1, &[("base:flour_wheat", 2), ("base:sugar", 1), ("base:egg", 1), ("base:butter", 1), ("base:produce_berry", 1)], &[], false),
    r("base:dish_cake_choc", "巧克力蛋糕", C1, &[("base:flour_wheat", 2), ("base:sugar", 1), ("base:egg", 1), ("base:butter", 1), ("base:chocolate", 1)], &[], false),
    r("base:dish_cake_cheese", "奶酪蛋糕", C1, &[("base:flour_wheat", 2), ("base:sugar", 1), ("base:egg", 1), ("base:cheese", 1)], &[], false),
    r("base:dish_cookie_plain", "糖饼干", C2, &[("base:flour_wheat", 1), ("base:sugar", 1), ("base:butter", 1)], &[], false),
    r("base:dish_cookie_nut", "坚果饼干", C2, &[("base:flour_wheat", 1), ("base:sugar", 1), ("base:butter", 1), ("base:nut", 1)], &[], false),
    r("base:dish_cookie_choc", "巧克力饼干", C2, &[("base:flour_wheat", 1), ("base:sugar", 1), ("base:butter", 1), ("base:chocolate", 1)], &[], false),
    r("base:dish_cookie_barley", "大麦饼干", C2, &[("base:flour_barley", 1), ("base:sugar", 1), ("base:butter", 1)], &[], false),
    r("base:dish_frozen_plain", "奶冻", C3, &[("base:cream", 1), ("base:sugar", 1), ("base:ice_shard", 1)], &[], false),
    r("base:dish_frozen_berry", "浆果冻", C3, &[("base:cream", 1), ("base:sugar", 1), ("base:ice_shard", 1), ("base:produce_berry", 1)], &[], false),
    r("base:dish_frozen_choc", "巧克力冻", C3, &[("base:cream", 1), ("base:sugar", 1), ("base:ice_shard", 1), ("base:chocolate", 1)], &[], false),
    r("base:dish_frozen_citrus", "柑橘冻", C3, &[("base:cream", 1), ("base:sugar", 1), ("base:ice_shard", 1), ("base:citrus", 1)], &[], false),
    r("base:dish_pickle_cucumber", "腌黄瓜", C4, &[("base:produce_cucumber", 2), ("base:salt", 1)], &[("base:vinegar", 1)], false),
    r("base:dish_pickle_cabbage", "腌甘蓝", C4, &[("base:produce_cabbage", 2), ("base:salt", 1)], &[("base:vinegar", 1)], false),
    r("base:dish_pickle_carrot", "腌胡萝卜", C4, &[("base:produce_carrot", 2), ("base:salt", 1)], &[("base:vinegar", 1)], false),
    r("base:dish_pickle_chili", "腌辣椒", C4, &[("base:produce_chili", 2), ("base:salt", 1)], &[("base:vinegar", 1)], false),
    r("base:dish_stirfry_egg_tomato", "番茄炒蛋", C5, &[("base:egg", 1), ("base:produce_tomato", 2)], &[], false),
    r("base:dish_stirfry_meat_chili", "辣椒炒肉", C5, &[("base:meat_raw", 1), ("base:produce_chili", 2)], &[], false),
    r("base:dish_stirfry_meat_cabbage", "甘蓝炒肉", C5, &[("base:meat_raw", 1), ("base:produce_cabbage", 2)], &[], false),
    r("base:dish_stirfry_tofu_bean", "豆腐炒豆", C5, &[("base:tofu", 1), ("base:produce_bean", 2)], &[], false),
    r("base:dish_stirfry_fish_leek", "葱炒鱼", C5, &[("base:fish_raw", 1), ("base:produce_leek", 2)], &[], false),
    r("base:dish_skewer_meat_chili", "辣椒肉串", C6, &[("base:meat_raw", 1), ("base:produce_chili", 1)], &[], false),
    r("base:dish_skewer_meat_shroom", "菇肉串", C6, &[("base:meat_raw", 1), ("base:produce_shroom", 1)], &[], false),
    r("base:dish_skewer_fish_citrus", "柑橘鱼串", C6, &[("base:fish_raw", 1), ("base:citrus", 1)], &[], false),
];

/// 按物品标识查配方。
pub fn recipe(id: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.id == id)
}

/// 按物品标识取食材；只含本组用到的食材，均可入菜。
pub fn ingredient(id: &str) -> Option<Ingredient> {
    let &(id, label, category, satiety) = INGREDIENTS.iter().find(|i| i.0 == id)?;
    Some(Ingredient {
        id: id.into(),
        label: label.into(),
        category,
        satiety,
        fillable: true,
    })
}

fn fill_of(id: &str) -> Option<Fill> {
    Some(ingredient(id)?.category.map_or(Fill::Any, Fill::Cat))
}

/// 把配方转成 `DishTemplate`：每种食材一个固定份数的槽位，可选配料排在最后，可不放。
pub fn template(r: &Recipe) -> Option<DishTemplate> {
    let mut slots = Vec::new();
    for &(id, n) in r.parts {
        slots.push(Slot {
            fill: fill_of(id)?,
            min: n,
            max: n,
        });
    }
    for &(id, n) in r.optional {
        slots.push(Slot {
            fill: fill_of(id)?,
            min: 0,
            max: n,
        });
    }
    Some(DishTemplate {
        key: r.id.into(),
        processes: r.processes.iter().map(|p| (*p).into()).collect(),
        slots,
        name: r.name.into(),
        name_empty: None,
    })
}

/// 做菜失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CookError {
    /// 没有这个配方。
    UnknownRecipe(String),
    /// 这个配方不接受该可选配料。
    NotOptional(String),
    /// 食材与模板不符。
    Compose(ComposeError),
}

/// 按配方标识用登记的食材和份数做一道菜，饱足值与类别由 `compose` 得出。
pub fn cook(id: &str) -> Result<Dish, CookError> {
    cook_with(id, &[])
}

/// 同 `cook`，另加若干份可选配料（每个标识一份）；不在配方可选表里的配料被拒绝。
pub fn cook_with(id: &str, extras: &[&str]) -> Result<Dish, CookError> {
    let unknown = || CookError::UnknownRecipe(id.into());
    let r = recipe(id).ok_or_else(unknown)?;
    let t = template(r).ok_or_else(unknown)?;
    let mut picked = Vec::new();
    for p in r.parts {
        picked.push((ingredient(p.0).ok_or_else(unknown)?, usize::from(p.1)));
    }
    for o in r.optional {
        let n = extras.iter().filter(|e| **e == o.0).count();
        picked.push((ingredient(o.0).ok_or_else(unknown)?, n));
    }
    if let Some(bad) = extras
        .iter()
        .find(|e| !r.optional.iter().any(|o| o.0 == **e))
    {
        return Err(CookError::NotOptional((*bad).into()));
    }
    let picks: Vec<Vec<&Ingredient>> = picked.iter().map(|(i, n)| vec![i; *n]).collect();
    compose(&t, &picks).map_err(CookError::Compose)
}

fn provides() -> impl Iterator<Item = &'static (&'static str, &'static [&'static str])> {
    PROVIDES.iter().chain(EXTRA_PROVIDES)
}

/// 只提供单一工序的手工炊具标识；多工序的电灶不算。
pub fn machine_for(process: &str) -> Option<&'static str> {
    provides()
        .find(|(_, p)| p.len() == 1 && p[0] == process)
        .map(|(id, _)| *id)
}

/// 配方所需的手工炊具，按工序先后排列。
pub fn machines_needed(r: &Recipe) -> Vec<&'static str> {
    r.processes.iter().filter_map(|p| machine_for(p)).collect()
}

/// 手上这些炊具凑不出的工序；为空即可开做。
pub fn missing_for(r: &Recipe, machines: &[&str]) -> Vec<String> {
    let have: BTreeSet<&str> = provides()
        .filter(|(id, _)| machines.contains(id))
        .flat_map(|(_, p)| p.iter().copied())
        .collect();
    r.processes
        .iter()
        .filter(|p| !have.contains(**p))
        .map(|p| (*p).to_owned())
        .collect()
}
