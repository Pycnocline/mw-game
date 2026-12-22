//! 工具属性：物品数据里的 `tool` 字段。

use serde::Deserialize;

use crate::item::{ItemRegistry, ItemStack};

/// 附加数据中存放工具已损耗耐久的键（小端 4 字节 `u32`）。
pub const TOOL_WEAR_KEY: &str = "tool.wear";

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
    /// 剪刀：快速修剪树叶与藤蔓。
    Shears,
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

impl ItemRegistry {
    /// 读取工具堆叠当前已损耗的耐久值，未损耗或数据异常时返回 `0`。
    pub fn tool_wear(&self, stack: ItemStack) -> u32 {
        self.entry(stack, TOOL_WEAR_KEY)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes.as_slice()).ok())
            .map(u32::from_le_bytes)
            .unwrap_or(0)
    }

    /// 返回工具的 `(剩余耐久, 最大耐久)`；非工具返回 `None`。
    pub fn tool_durability(&self, stack: ItemStack) -> Option<(u32, u32)> {
        let spec = self.get(stack.item).tool?;
        Some((
            spec.max_durability.saturating_sub(self.tool_wear(stack)),
            spec.max_durability,
        ))
    }

    /// 对工具扣除 `amount` 点耐久：非工具原样返回，耗尽时返回 `None`。
    pub fn damage_tool(&self, stack: ItemStack, amount: u32) -> Option<ItemStack> {
        let Some(spec) = self.get(stack.item).tool else {
            return Some(stack);
        };
        let new_wear = self.tool_wear(stack).saturating_add(amount);
        if new_wear >= spec.max_durability {
            return None;
        }
        Some(self.with_entry(
            stack,
            TOOL_WEAR_KEY,
            (new_wear > 0).then(|| new_wear.to_le_bytes().to_vec()),
        ))
    }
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
