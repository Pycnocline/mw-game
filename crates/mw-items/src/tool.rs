//! 工具属性：物品数据里的 `tool` 字段。

use serde::Deserialize;

/// 工具类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// 镐：挖掘岩石与矿石。
    Pickaxe,
    /// 斧：砍伐木材。
    Axe,
    /// 铲：挖掘泥土、沙砾与雪。
    Shovel,
}

/// 物品的工具规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct ToolSpec {
    /// 工具类别。
    pub kind: ToolKind,
    /// 工具等级。
    pub tier: u8,
    /// 挖掘速度倍率（百分比，至少 100）。
    pub speed_pct: u16,
    /// 最大耐久度。
    pub max_durability: u32,
}

#[cfg(test)]
mod tests {
    use crate::ItemRegistry;

    #[test]
    fn validates_tool_stack_and_speed() {
        let bad_stack = r#"{"items":[{"key":"p","name":"镐","category":"tool","max_stack":2,"tool":{"kind":"pickaxe","tier":1,"speed_pct":200,"max_durability":60}}]}"#;
        assert!(ItemRegistry::from_json(bad_stack).is_err());

        let bad_speed = r#"{"items":[{"key":"p","name":"镐","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":99,"max_durability":60}}]}"#;
        assert!(ItemRegistry::from_json(bad_speed).is_err());

        let ok = r#"{"items":[{"key":"p","name":"镐","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":200,"max_durability":60}}]}"#;
        assert!(ItemRegistry::from_json(ok).is_ok());
    }
}
