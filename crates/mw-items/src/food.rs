//! 食物：物品数据里的 `food` 字段。吃的规则不在这里，只声明“能吃、饱足多少、属于哪些类”。

use serde::Deserialize;

/// 可食用物品的声明。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Food {
    /// 基础饱足点数，按饮食强度折算后加到饱腹条。
    pub satiety: u32,
    /// 营养类别名，如 `produce`、`meat_egg`。名字的含义由饮食规则解释。
    #[serde(default)]
    pub groups: Vec<String>,
}
