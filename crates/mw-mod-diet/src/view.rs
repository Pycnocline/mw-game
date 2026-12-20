//! 只读视图与基础状态集合。

use crate::{category, PlayerDiet};
use mw_diet::{Category, ZeroEffect};
use std::collections::{BTreeMap, BTreeSet};

/// 食物定义：基础饱足与营养类别名，与物品定义的 `food` 字段一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoodInfo {
    /// 基础饱足点数。
    pub satiety: u32,
    /// 营养类别名，未知类别名被忽略（与现有进食一致）。
    pub groups: Vec<String>,
}

impl FoodInfo {
    /// 解出规则库营养类别。
    pub fn categories(&self) -> Vec<Category> {
        self.groups.iter().filter_map(|g| category(g)).collect()
    }
}

/// 饥饿只提供的限制，从不扣生命（扣血归体征域）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// 是否禁止疾跑。
    pub sprint_blocked: bool,
    /// 是否允许自然回复。
    pub regen_allowed: bool,
}

impl Limits {
    /// 无限制，创造模式使用。
    pub const NONE: Limits = Limits {
        sprint_blocked: false,
        regen_allowed: true,
    };

    /// 由空腹效果得出限制。
    pub fn of(effect: ZeroEffect) -> Self {
        Self {
            sprint_blocked: effect == ZeroEffect::NoRegenNoSprint,
            regen_allowed: effect == ZeroEffect::None,
        }
    }
}

/// 饮食域的只读视图，由宿主实现。
pub trait DietRead {
    /// 玩家饮食状态，不在场为 `None`。
    fn diet(&self, player: u64) -> Option<&PlayerDiet>;
    /// 玩家饮食修订，不在场为 0。
    fn rev(&self, player: u64) -> u64;
    /// 玩家是否处于创造模式（由玩家域的模式得出，由宿主传入）。
    fn creative(&self, player: u64) -> bool;
    /// 物品的食物定义，非食物为 `None`。
    fn food(&self, item: &str) -> Option<FoodInfo>;
    /// 当前限制。创造模式无限制，玩家不在场为 `None`。
    fn limits(&self, player: u64) -> Option<Limits> {
        let diet = self.diet(player)?;
        Some(if self.creative(player) {
            Limits::NONE
        } else {
            Limits::of(diet.effect())
        })
    }
}

/// 全部玩家的基础饮食状态，也是 [`DietRead`] 的参考实现。
#[derive(Clone, Debug, Default)]
pub struct Diets {
    pub(crate) players: BTreeMap<u64, PlayerDiet>,
    pub(crate) revs: BTreeMap<u64, u64>,
    creative: BTreeSet<u64>,
    foods: BTreeMap<String, FoodInfo>,
}

impl Diets {
    /// 空集合。
    pub fn new() -> Self {
        Self::default()
    }
    /// 登记或替换玩家状态（入场、读档），不改修订。
    pub fn insert(&mut self, player: u64, diet: PlayerDiet) {
        self.players.insert(player, diet);
    }
    /// 玩家状态。
    pub fn get(&self, player: u64) -> Option<&PlayerDiet> {
        self.players.get(&player)
    }
    /// 标记玩家是否处于创造模式。
    pub fn set_creative(&mut self, player: u64, on: bool) {
        if on {
            self.creative.insert(player);
        } else {
            self.creative.remove(&player);
        }
    }
    /// 登记食物定义。
    pub fn set_food(&mut self, item: impl Into<String>, food: FoodInfo) {
        self.foods.insert(item.into(), food);
    }
}

impl DietRead for Diets {
    fn diet(&self, player: u64) -> Option<&PlayerDiet> {
        self.players.get(&player)
    }
    fn rev(&self, player: u64) -> u64 {
        self.revs.get(&player).copied().unwrap_or(0)
    }
    fn creative(&self, player: u64) -> bool {
        self.creative.contains(&player)
    }
    fn food(&self, item: &str) -> Option<FoodInfo> {
        self.foods.get(item).cloned()
    }
}
