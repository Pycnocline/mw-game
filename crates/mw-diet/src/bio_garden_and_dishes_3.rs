//! 园艺与菜肴（3/4）：各谷粉饼与果汁饮的配方、炊具工序与饱足计算。
//!
//! 每道菜由登记的食材与工序组成，饱足值与类别由 `compose` 按食材饱足值和工序数算出，
//! 不在表里重复登记。全部为整数运算，同样输入得到同样结果。
#![deny(missing_docs)]

use crate::{
    compose, missing_processes, Category, ComposeError, Dish, DishTemplate, Fill, Ingredient, Slot,
    PROVIDES,
};
use std::collections::BTreeSet;

/// 一道菜的登记配方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// 菜肴物品标识。
    pub id: &'static str,
    /// 菜肴显示名。
    pub name: &'static str,
    /// 做法：炖、煎、饼、饮、酱。
    pub craft: &'static str,
    /// 所需工序，按先后排列。
    pub processes: &'static [&'static str],
    /// 食材标识与份数。
    pub parts: &'static [(&'static str, u8)],
}

/// 本组菜肴用到的食材：标识、显示名、类别、饱足值（取自食材登记）。
pub const INGREDIENTS: &[(&str, &str, Category, u32)] = &[
    ("base:egg", "鸡蛋", Category::MeatEgg, 2),
    ("base:flour_maize", "玉米粉", Category::Grain, 2),
    ("base:flour_rice", "稻米粉", Category::Grain, 2),
    ("base:flour_rye", "黑麦粉", Category::Grain, 2),
    ("base:flour_wheat", "麦粉", Category::Grain, 2),
    ("base:milk", "鲜奶", Category::Dairy, 2),
    ("base:produce_berry", "浆果", Category::Produce, 1),
    ("base:produce_carrot", "胡萝卜", Category::Produce, 1),
    ("base:produce_melon", "甜瓜", Category::Produce, 1),
    ("base:produce_pumpkin", "南瓜", Category::Produce, 2),
    ("base:produce_tomato", "番茄", Category::Produce, 1),
];

const BAKE: (&str, &[&str]) = ("饼", &["烤"]);
const DRINK: (&str, &[&str]) = ("饮", &["榨"]);

const fn r(
    id: &'static str,
    name: &'static str,
    craft: (&'static str, &'static [&'static str]),
    parts: &'static [(&'static str, u8)],
) -> Recipe {
    Recipe {
        id,
        name,
        craft: craft.0,
        processes: craft.1,
        parts,
    }
}

/// 本组全部菜肴配方。
#[rustfmt::skip]
pub const RECIPES: &[Recipe] = &[
    r("base:dish_bake_wheat_pumpkin", "南瓜饼", BAKE, &[("base:flour_wheat", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_wheat_carrot", "胡萝卜饼", BAKE, &[("base:flour_wheat", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_wheat_milk", "鲜奶饼", BAKE, &[("base:flour_wheat", 2), ("base:milk", 1)]),
    r("base:dish_bake_wheat_egg", "鸡蛋饼", BAKE, &[("base:flour_wheat", 2), ("base:egg", 1)]),
    r("base:dish_bake_rye", "黑麦烤饼", BAKE, &[("base:flour_rye", 2)]),
    r("base:dish_bake_rye_berry", "黑麦浆果饼", BAKE, &[("base:flour_rye", 2), ("base:produce_berry", 1)]),
    r("base:dish_bake_rye_pumpkin", "黑麦南瓜饼", BAKE, &[("base:flour_rye", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_rye_carrot", "黑麦胡萝卜饼", BAKE, &[("base:flour_rye", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_rye_milk", "黑麦鲜奶饼", BAKE, &[("base:flour_rye", 2), ("base:milk", 1)]),
    r("base:dish_bake_rye_egg", "黑麦鸡蛋饼", BAKE, &[("base:flour_rye", 2), ("base:egg", 1)]),
    r("base:dish_bake_rice", "稻米烤饼", BAKE, &[("base:flour_rice", 2)]),
    r("base:dish_bake_rice_berry", "稻米浆果饼", BAKE, &[("base:flour_rice", 2), ("base:produce_berry", 1)]),
    r("base:dish_bake_rice_pumpkin", "稻米南瓜饼", BAKE, &[("base:flour_rice", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_rice_carrot", "稻米胡萝卜饼", BAKE, &[("base:flour_rice", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_rice_milk", "稻米鲜奶饼", BAKE, &[("base:flour_rice", 2), ("base:milk", 1)]),
    r("base:dish_bake_rice_egg", "稻米鸡蛋饼", BAKE, &[("base:flour_rice", 2), ("base:egg", 1)]),
    r("base:dish_bake_maize", "玉米烤饼", BAKE, &[("base:flour_maize", 2)]),
    r("base:dish_bake_maize_berry", "玉米浆果饼", BAKE, &[("base:flour_maize", 2), ("base:produce_berry", 1)]),
    r("base:dish_bake_maize_pumpkin", "玉米南瓜饼", BAKE, &[("base:flour_maize", 2), ("base:produce_pumpkin", 1)]),
    r("base:dish_bake_maize_carrot", "玉米胡萝卜饼", BAKE, &[("base:flour_maize", 2), ("base:produce_carrot", 1)]),
    r("base:dish_bake_maize_milk", "玉米鲜奶饼", BAKE, &[("base:flour_maize", 2), ("base:milk", 1)]),
    r("base:dish_bake_maize_egg", "玉米鸡蛋饼", BAKE, &[("base:flour_maize", 2), ("base:egg", 1)]),
    r("base:dish_drink_berry", "浆果饮", DRINK, &[("base:produce_berry", 2)]),
    r("base:dish_drink_berry_milk", "浆果奶饮", DRINK, &[("base:produce_berry", 2), ("base:milk", 1)]),
    r("base:dish_drink_melon", "甜瓜饮", DRINK, &[("base:produce_melon", 2)]),
    r("base:dish_drink_melon_milk", "甜瓜奶饮", DRINK, &[("base:produce_melon", 2), ("base:milk", 1)]),
    r("base:dish_drink_tomato", "番茄饮", DRINK, &[("base:produce_tomato", 2)]),
    r("base:dish_drink_tomato_milk", "番茄奶饮", DRINK, &[("base:produce_tomato", 2), ("base:milk", 1)]),
    r("base:dish_drink_carrot", "胡萝卜饮", DRINK, &[("base:produce_carrot", 2)]),
    r("base:dish_drink_carrot_milk", "胡萝卜奶饮", DRINK, &[("base:produce_carrot", 2), ("base:milk", 1)]),
];

/// 按物品标识查配方。
pub fn recipe(id: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.id == id)
}

/// 按物品标识取食材；只含本组用到的食材，均可入菜。
pub fn ingredient(id: &str) -> Option<Ingredient> {
    let &(id, label, cat, satiety) = INGREDIENTS.iter().find(|i| i.0 == id)?;
    Some(Ingredient {
        id: id.into(),
        label: label.into(),
        category: Some(cat),
        satiety,
        fillable: true,
    })
}

/// 把配方转成 `DishTemplate`：每种食材一个固定份数的槽位，类别取食材类别。
pub fn template(r: &Recipe) -> Option<DishTemplate> {
    let mut slots = Vec::new();
    for &(id, n) in r.parts {
        let cat = ingredient(id)?.category?;
        slots.push(Slot {
            fill: Fill::Cat(cat),
            min: n,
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
    /// 食材与模板不符。
    Compose(ComposeError),
}

/// 按配方标识用登记的食材和份数做一道菜，饱足值与类别由 `compose` 得出。
pub fn cook(id: &str) -> Result<Dish, CookError> {
    let unknown = || CookError::UnknownRecipe(id.into());
    let r = recipe(id).ok_or_else(unknown)?;
    let t = template(r).ok_or_else(unknown)?;
    let items: Vec<Ingredient> = r.parts.iter().filter_map(|p| ingredient(p.0)).collect();
    let picks: Vec<Vec<&Ingredient>> = r
        .parts
        .iter()
        .zip(&items)
        .map(|(p, i)| vec![i; usize::from(p.1)])
        .collect();
    compose(&t, &picks).map_err(CookError::Compose)
}

/// 只提供单一工序的手工炊具标识；多工序的电灶不算。
pub fn machine_for(process: &str) -> Option<&'static str> {
    PROVIDES
        .iter()
        .find(|(_, p)| p.len() == 1 && p[0] == process)
        .map(|(id, _)| *id)
}

/// 配方所需的手工炊具，按工序先后排列。
pub fn machines_needed(r: &Recipe) -> Vec<&'static str> {
    r.processes.iter().filter_map(|p| machine_for(p)).collect()
}

/// 手上这些炊具凑不出的工序；为空即可开做。
pub fn missing_for(r: &Recipe, machines: &[&str]) -> Vec<String> {
    let have: BTreeSet<String> = PROVIDES
        .iter()
        .filter(|(id, _)| machines.contains(id))
        .flat_map(|(_, p)| p.iter().map(|s| (*s).to_owned()))
        .collect();
    let t = DishTemplate {
        key: String::new(),
        processes: r.processes.iter().map(|p| (*p).into()).collect(),
        slots: Vec::new(),
        name: String::new(),
        name_empty: None,
    };
    missing_processes(&t, &have)
}
