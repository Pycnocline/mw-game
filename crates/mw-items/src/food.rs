//! 食物：物品数据里的 `food` 字段。吃的规则不在这里，只声明“能吃、饱足多少、饱和度与时长、属于哪些类”。

use serde::Deserialize;

/// 默认进食时长，毫秒。
pub const DEFAULT_EAT_MS: u32 = 1600;

/// 可食用物品的声明。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Food {
    /// 基础饱足点数，加到饱腹条。
    pub satiety: u32,
    /// 营养类别名，如 `produce`、`meat_egg`。名字的含义由饮食规则解释。
    #[serde(default)]
    pub groups: Vec<String>,
    /// 可选饱和度（毫点，1000 毫点 = 1 点）；缺省由饮食规则按 `satiety` 和营养类别推导。
    #[serde(default)]
    pub saturation: Option<u32>,
    /// 可选进食时长（毫秒）；缺省为 [`DEFAULT_EAT_MS`]。
    #[serde(default)]
    pub eat_ms: Option<u32>,
    /// 饱腹已满时是否仍允许食用，默认 `false`。
    #[serde(default)]
    pub always_edible: bool,
}

impl Food {
    /// 实际进食时长，毫秒。
    pub fn eat_duration_ms(&self) -> u32 {
        self.eat_ms.unwrap_or(DEFAULT_EAT_MS)
    }

    /// 实际饱和度（毫点，1000 毫点 = 1 点），缺省时按与饮食规则一致的类别系数推导。
    pub fn effective_saturation_milli(&self) -> u32 {
        if let Some(s) = self.saturation {
            return s.min(20_000);
        }
        let factor = if self
            .groups
            .iter()
            .any(|g| matches!(g.as_str(), "meat_egg" | "grain" | "dairy"))
        {
            1_200
        } else if self
            .groups
            .iter()
            .any(|g| matches!(g.as_str(), "produce" | "plant_protein"))
        {
            600
        } else {
            800
        };
        self.satiety.saturating_mul(factor).min(20_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_legacy_and_extended_food_json() {
        let legacy: Food =
            serde_json::from_str(r#"{"satiety":4,"groups":["produce"]}"#).expect("legacy food");
        assert_eq!(legacy.satiety, 4);
        assert_eq!(legacy.groups, ["produce"]);
        assert_eq!(legacy.saturation, None);
        assert_eq!(legacy.eat_ms, None);
        assert_eq!(legacy.eat_duration_ms(), DEFAULT_EAT_MS);
        assert_eq!(legacy.effective_saturation_milli(), 2_400);
        assert!(!legacy.always_edible);

        let grain: Food =
            serde_json::from_str(r#"{"satiety":5,"groups":["grain"]}"#).expect("grain food");
        assert_eq!(grain.effective_saturation_milli(), 6_000);

        let plain: Food = serde_json::from_str(r#"{"satiety":3}"#).expect("plain food");
        assert_eq!(plain.effective_saturation_milli(), 2_400);

        let ext: Food = serde_json::from_str(
            r#"{"satiety":6,"groups":["meat_egg"],"saturation":7200,"eat_ms":2400,"always_edible":true}"#,
        )
        .expect("extended food");
        assert_eq!(ext.saturation, Some(7200));
        assert_eq!(ext.effective_saturation_milli(), 7_200);
        assert_eq!(ext.eat_duration_ms(), 2400);
        assert!(ext.always_edible);
    }
}
