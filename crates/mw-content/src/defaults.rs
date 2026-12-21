//! 机器的默认配方：同一种料有多条配方时，自动加工选哪一条。
//!
//! 规则写在 `data/default_recipes.json`：输出物品键命中的配方是默认配方。
//! 同一种料只有一条配方的机器不用登记，自动就是默认。

use serde::Deserialize;

/// 默认配方数据文件。
pub const DEFAULT_RECIPES_JSON: &str = include_str!("../data/default_recipes.json");

#[derive(Deserialize)]
struct Raw {
    output_keys: Vec<String>,
    output_key_prefixes: Vec<String>,
}

/// 哪些输出物品键的配方是默认配方。
pub struct DefaultRecipes(Raw);

impl DefaultRecipes {
    /// 读内置数据文件。
    pub fn builtin() -> Result<Self, String> {
        serde_json::from_str(DEFAULT_RECIPES_JSON)
            .map(Self)
            .map_err(|e| format!("default_recipes.json: {e}"))
    }

    /// 输出物品键 `key`（不带 `base:`）对应的配方是否为默认配方。
    pub fn is_default_output(&self, key: &str) -> bool {
        self.0.output_keys.iter().any(|k| k == key)
            || self
                .0
                .output_key_prefixes
                .iter()
                .any(|p| key.starts_with(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gears_are_default_tubes_are_not() {
        let d = DefaultRecipes::builtin().unwrap();
        assert!(d.is_default_output("gear"));
        assert!(d.is_default_output("gear_copper"));
        assert!(!d.is_default_output("iron_tube"));
        assert!(!d.is_default_output("iron_dust"));
    }
}
