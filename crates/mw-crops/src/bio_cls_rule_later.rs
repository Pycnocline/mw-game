//! 饮食规则数据项（later）：份量分级、饱足提示、食物提示、营养面板、菜谱排序、食谱图鉴。
//!
//! 全部只读展示规则，整数运算，同样输入得到同样结果；不带任何减益，也没有命令入口。
//! 饮食预设、最近 12 次进食窗口与营养阈值沿用 `bio_misc`。

use crate::bio_misc::{DietPreset, Nutrients, NUTRIENT_MIN, VARIETY_WINDOW};
use std::collections::BTreeSet;

/// 菜品份量分级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MealClass {
    /// 小食：饱足值 2 及以下。
    Snack,
    /// 轻食：3 至 5。
    Light,
    /// 正餐：6 至 9。
    Main,
    /// 大餐：10 及以上。
    Feast,
}

impl MealClass {
    /// 进食时长，游戏毫秒：0.8、1.2、1.6、2.4 秒。
    pub fn eating_ms(self) -> u32 {
        match self {
            Self::Snack => 800,
            Self::Light => 1200,
            Self::Main => 1600,
            Self::Feast => 2400,
        }
    }
}

/// 按折算前的饱足值分档（严格预设下也按折算前，所以不取预设）。
pub fn meal_class(base_satiety: u32) -> MealClass {
    match base_satiety {
        0..=2 => MealClass::Snack,
        3..=5 => MealClass::Light,
        6..=9 => MealClass::Main,
        _ => MealClass::Feast,
    }
}

/// 状态栏的饱足提示五档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HungerStatus {
    /// 饱。
    Full,
    /// 微饿。
    Peckish,
    /// 饿。
    Hungry,
    /// 很饿。
    Starving,
    /// 空。
    Empty,
}

impl HungerStatus {
    /// 状态栏显示的文字。
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "饱",
            Self::Peckish => "微饿",
            Self::Hungry => "饿",
            Self::Starving => "很饿",
            Self::Empty => "空",
        }
    }
    /// 是否带减益：永远没有，只是文字提示。
    pub fn has_penalty(self) -> bool {
        false
    }
}

/// 饱足提示：标准与严格预设按当前占上限的比例取不超过它的最大档位
/// （100%、75%、50%、25%、0）；轻松预设不启用饱腹，返回空。上限为 0 时视为空。
pub fn hunger_status(p: DietPreset, current: u32, max: u32) -> Option<HungerStatus> {
    p.decay_ms()?;
    let at = |pct: u64| u64::from(current) * 100 >= pct * u64::from(max);
    Some(if max == 0 {
        HungerStatus::Empty
    } else if at(100) {
        HungerStatus::Full
    } else if at(75) {
        HungerStatus::Peckish
    } else if at(50) {
        HungerStatus::Hungry
    } else if at(25) {
        HungerStatus::Starving
    } else {
        HungerStatus::Empty
    })
}

/// 食物悬浮说明中“吃过几次”一行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tried {
    /// 从未吃过，显示“尚未尝过”。
    Never,
    /// 最近 12 次进食里吃过的次数，可以是 0（以前吃过，但已不在窗口内）。
    Recent(usize),
}

impl Tried {
    /// 显示文字：从未吃过为“尚未尝过”，否则为“最近 12 次吃过 N 次”。
    pub fn text(self) -> String {
        match self {
            Self::Never => "尚未尝过".to_owned(),
            Self::Recent(n) => format!("最近 {VARIETY_WINDOW} 次吃过 {n} 次"),
        }
    }
}

/// 食物悬浮说明的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoodTooltip {
    /// 饱足值（按当前预设折算后）。
    pub satiety: u32,
    /// 营养类别（0 谷物、1 蔬果、2 肉蛋、3 乳品）；不计营养的为空。
    pub nutrient: Option<u8>,
    /// 吃过几次。
    pub tried: Tried,
}

/// 生成食物提示。`history` 为进食记录（最新在末尾），`ever_eaten` 由食谱记录提供，
/// 两者同源于同一份进食账；从未吃过则写“尚未尝过”。
pub fn food_tooltip(
    p: DietPreset,
    dish: &str,
    base_satiety: u32,
    nutrient: Option<u8>,
    history: &[&str],
    ever_eaten: bool,
) -> FoodTooltip {
    let from = history.len().saturating_sub(VARIETY_WINDOW);
    let n = history[from..].iter().filter(|d| **d == dish).count();
    FoodTooltip {
        satiety: crate::bio_misc::dish_satiety(p, base_satiety),
        nutrient,
        tried: if n == 0 && !ever_eaten {
            Tried::Never
        } else {
            Tried::Recent(n)
        },
    }
}

/// 营养面板一行：当前值、是否达到增益阈值、最近一次补充来源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelRow {
    /// 当前营养值。
    pub value: u32,
    /// 增益阈值的位置（50）。
    pub threshold: u32,
    /// 是否已达阈值。
    pub reached: bool,
    /// 最近一次补充来源（菜品标识）；没有则为空。
    pub last_source: Option<String>,
}

/// 营养面板：四类各一行；只读，不改动传入的数据。
pub fn nutrient_panel(values: Nutrients, last_sources: &[Option<&str>; 4]) -> [PanelRow; 4] {
    std::array::from_fn(|i| PanelRow {
        value: values[i],
        threshold: NUTRIENT_MIN,
        reached: values[i] >= NUTRIENT_MIN,
        last_source: last_sources[i].map(str::to_owned),
    })
}

/// 菜谱视图的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeRow {
    /// 菜名。
    pub name: String,
    /// 饱足值。
    pub satiety: u32,
    /// 营养类别序号，不计营养的排在最后（取 255）。
    pub nutrient: u8,
    /// 已吃次数。
    pub eaten: u32,
    /// 材料是否够。
    pub enough: bool,
    /// 队伍是否做出过（来自食谱图鉴）。
    pub cooked: bool,
}

/// 排序键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    /// 按名称。
    Name,
    /// 按饱足值。
    Satiety,
    /// 按营养类别。
    Nutrient,
    /// 按已吃次数。
    Eaten,
}

/// 材料筛选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// 全部。
    All,
    /// 只看材料够的。
    Enough,
    /// 只看材料不够的。
    NotEnough,
}

/// 筛选并排序（升序，同键按名称，稳定）；不改动传入的列表。
pub fn recipe_view(rows: &[RecipeRow], key: SortKey, filter: Filter) -> Vec<RecipeRow> {
    let mut v: Vec<RecipeRow> = rows
        .iter()
        .filter(|r| match filter {
            Filter::All => true,
            Filter::Enough => r.enough,
            Filter::NotEnough => !r.enough,
        })
        .cloned()
        .collect();
    v.sort_by(|a, b| {
        let k = match key {
            SortKey::Name => std::cmp::Ordering::Equal,
            SortKey::Satiety => a.satiety.cmp(&b.satiety),
            SortKey::Nutrient => a.nutrient.cmp(&b.nutrient),
            SortKey::Eaten => a.eaten.cmp(&b.eaten),
        };
        k.then_with(|| a.name.cmp(&b.name))
    });
    v
}

/// 食谱图鉴：队伍做出过的菜。与最近 12 次进食无关，只提供收集进度与“已做过”标记。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    cooked: BTreeSet<String>,
}

impl Atlas {
    /// 登记一道菜；首次做出返回真。
    pub fn register(&mut self, dish: &str) -> bool {
        self.cooked.insert(dish.to_owned())
    }
    /// 是否做出过。
    pub fn is_cooked(&self, dish: &str) -> bool {
        self.cooked.contains(dish)
    }
    /// 收集进度：（已做出种数，全部菜品种数）。
    pub fn progress(&self, total: usize) -> (usize, usize) {
        (self.cooked.len(), total)
    }
}
