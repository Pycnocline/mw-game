//! 园艺与菜肴（1/4）：野生菜园与野生种子袋、收获物与粉类食材的类别和饱足值、基础炊具的工序。
//!
//! 抽取只吃调用方给的整数掷值，等权取作物表；全部为整数运算，同样输入得到同样结果。
#![deny(missing_docs)]

use crate::{Category, Ingredient, PROVIDES};
use std::collections::BTreeSet;

/// 野生种子袋的物品标识。
pub const SEED_BAG_WILD: &str = "base:seed_bag_wild";
/// 野生菜园的方块标识。
pub const WILD_GARDEN: &str = "base:wild_garden";
/// 野生菜园每次采摘得到的种子袋数。
pub const WILD_GARDEN_BAGS: usize = 3;
/// 电灶的方块标识，档位 1。
pub const STOVE_ELECTRIC: &str = "base:stove_electric_t1";
/// 电灶所属档位。
pub const STOVE_TIER: u8 = 1;

/// 种子袋的性状三项，取值与登记册一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedTraits {
    /// 长势。
    pub growth: u8,
    /// 结实。
    pub yield_: u8,
    /// 抗性。
    pub resist: u8,
}

/// 野生种子袋的固定性状：长势 2、结实 2、抗性 2。
pub const WILD_SEED_TRAITS: SeedTraits = SeedTraits {
    growth: 2,
    yield_: 2,
    resist: 2,
};

/// 打开野生种子袋得到的作物，种类由区域作物表决定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenedBag<'a> {
    /// 区域作物表里抽到的作物标识。
    pub crop: &'a str,
    /// 固定性状。
    pub traits: SeedTraits,
}

/// 打开一包野生种子：按区域作物表等权抽取，`roll` 为调用方给的整数掷值；表为空时返回 `None`。
pub fn open_seed_bag<'a>(table: &[&'a str], roll: u32) -> Option<OpenedBag<'a>> {
    let crop = *table.get(usize::try_from(roll).ok()? % table.len().max(1))?;
    Some(OpenedBag {
        crop,
        traits: WILD_SEED_TRAITS,
    })
}

/// 采摘一次野生菜园：得到 3 包野生种子，每包用一个掷值按区域作物表独立抽取。
pub fn pick_wild_garden<'a>(
    table: &[&'a str],
    rolls: [u32; WILD_GARDEN_BAGS],
) -> Option<[OpenedBag<'a>; WILD_GARDEN_BAGS]> {
    let [a, b, c] = rolls;
    Some([
        open_seed_bag(table, a)?,
        open_seed_bag(table, b)?,
        open_seed_bag(table, c)?,
    ])
}

/// 食材登记：标识、显示名、类别、饱足值（取自登记册说明列）。
pub const INGREDIENTS: &[(&str, &str, Category, u32)] = &[
    ("base:produce_wheat", "麦", Category::Grain, 2),
    ("base:produce_rye", "黑麦", Category::Grain, 2),
    ("base:produce_rice", "稻", Category::Grain, 2),
    ("base:produce_maize", "玉米", Category::Grain, 2),
    ("base:produce_carrot", "胡萝卜", Category::Produce, 1),
    ("base:produce_cabbage", "甘蓝", Category::Produce, 1),
    ("base:produce_potato", "薯", Category::Produce, 2),
    ("base:produce_bean", "豆", Category::Produce, 2),
    ("base:produce_pumpkin", "南瓜", Category::Produce, 2),
    ("base:produce_tomato", "番茄", Category::Produce, 1),
    ("base:produce_chili", "辣椒", Category::Produce, 1),
    ("base:produce_melon", "甜瓜", Category::Produce, 1),
    ("base:produce_berry", "浆果", Category::Produce, 1),
    ("base:flour_wheat", "麦粉", Category::Grain, 2),
    ("base:flour_rye", "黑麦粉", Category::Grain, 2),
    ("base:flour_rice", "米粉", Category::Grain, 2),
    ("base:flour_maize", "玉米粉", Category::Grain, 2),
    ("base:meat_raw", "生肉", Category::MeatEgg, 3),
    ("base:egg", "鸡蛋", Category::MeatEgg, 2),
    ("base:milk", "鲜奶", Category::Dairy, 2),
    ("base:wild_fruit", "野果", Category::Produce, 1),
];

/// 按标识取食材，可直接交给 `compose` 做菜。
pub fn ingredient(id: &str) -> Option<Ingredient> {
    let &(id, label, category, satiety) = INGREDIENTS.iter().find(|i| i.0 == id)?;
    Some(Ingredient {
        id: id.into(),
        label: label.into(),
        category: Some(category),
        satiety,
        fillable: true,
    })
}

/// 登记册写明由哪种收获物加工的粉：麦粒成麦粉、稻磨成米粉；其余未写明，返回 `None`。
pub fn flour_of(produce: &str) -> Option<&'static str> {
    match produce {
        "base:produce_wheat" => Some("base:flour_wheat"),
        "base:produce_rice" => Some("base:flour_rice"),
        _ => None,
    }
}

/// 炊具提供的工序；不是炊具或电灶以外的方块返回 `None`。
pub fn cookware_processes(id: &str) -> Option<&'static [&'static str]> {
    PROVIDES.iter().find(|p| p.0 == id).map(|p| p.1)
}

/// 炊具使用时是否消耗：刀板是手工炊具、不消耗；其余登记册未写，返回 `None`。
pub fn cookware_consumed(id: &str) -> Option<bool> {
    (id == "base:cookware_board").then_some(false)
}

/// 手上这些炊具合起来能做的工序集合。
pub fn processes_of(cookware: &[&str]) -> BTreeSet<String> {
    cookware
        .iter()
        .filter_map(|id| cookware_processes(id))
        .flat_map(|p| p.iter().map(|s| (*s).to_owned()))
        .collect()
}
