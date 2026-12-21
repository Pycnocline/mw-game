//! 指南嵌入组件：直接读取游戏数据生成物品卡与配方卡，不手写数值。

use crate::item::ItemRegistry;
use crate::recipe::{Kind, RecipeRegistry};

/// 嵌入组件种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind {
    /// 物品。
    Item,
    /// 配方。
    Recipe,
    /// 结构。
    Structure,
    /// 订单示例。
    OrderSample,
}

impl WidgetKind {
    /// 分片条目标识，如 `base:guide_widget_item`。
    pub fn id(self) -> &'static str {
        match self {
            Self::Item => "base:guide_widget_item",
            Self::Recipe => "base:guide_widget_recipe",
            Self::Structure => "base:guide_widget_structure",
            Self::OrderSample => "base:guide_widget_order_sample",
        }
    }
}

/// 物品卡：名称与堆叠上限都来自物品表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemCard {
    /// 物品标识。
    pub key: String,
    /// 显示名。
    pub name: String,
    /// 堆叠上限。
    pub max_stack: u32,
}

/// 配方卡：配料与产物按物品标识给出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeCard {
    /// 配方标识。
    pub id: String,
    /// 制作地点。
    pub station: String,
    /// 配料（物品标识，数量），按物品编号排序。
    pub inputs: Vec<(String, u32)>,
    /// 产物（物品标识，数量）。
    pub output: (String, u32),
    /// 设备加工耗时（游戏毫秒）；手工配方为 `None`。
    pub time_ms: Option<u32>,
}

/// 按标识读取物品卡；不存在返回 `None`。
pub fn item_card(items: &ItemRegistry, key: &str) -> Option<ItemCard> {
    let id = items.id(key)?;
    let d = items.get(id);
    Some(ItemCard {
        key: d.key.clone(),
        name: d.name.clone(),
        max_stack: items.max_stack(id),
    })
}

/// 按配方标识读取配方卡；不存在返回 `None`。
pub fn recipe_card(items: &ItemRegistry, recipes: &RecipeRegistry, id: &str) -> Option<RecipeCard> {
    let r = recipes.get(id)?;
    let name = |i| items.get(i).key.clone();
    Some(RecipeCard {
        id: r.id.clone(),
        station: r.station.clone(),
        inputs: r
            .ingredients()
            .iter()
            .map(|s| (name(s.item), s.count))
            .collect(),
        output: (name(r.output.item), r.output.count),
        time_ms: match r.kind {
            Kind::Process { time_ms, .. } => Some(time_ms),
            _ => None,
        },
    })
}
