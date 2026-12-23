//! 缺物品登记的流体配方：只丢那一条并说清是哪张配方缺什么，工厂线照常装配。
//!
//! 某个玩法包没装时，它的物品不在物品表里；引用这些物品的配方做不了，但不该连累别的机器。

use crate::content::Content;
use crate::data::FluidRecipeDef;
use mw_items::ItemRegistry;

/// 配方用到的物品是否都在表里；不在就记进 `unmade`（每张配方记一次）并打印原因。
pub(crate) fn known(r: &FluidRecipeDef, items: &ItemRegistry, unmade: &mut Vec<String>) -> bool {
    let missing = r
        .items
        .iter()
        .chain(&r.item_outputs)
        .find(|(k, _)| items.id(k).is_none());
    let Some((key, _)) = missing else {
        return true;
    };
    if !unmade.contains(&r.key) {
        eprintln!("mw-content: 配方 {} 缺物品 {key}，已跳过", r.key);
        unmade.push(r.key.clone());
    }
    false
}

impl Content {
    /// 因为缺物品登记而丢掉的流体配方名。
    pub fn unmade_recipes(&self) -> &[String] {
        &self.unmade
    }
}

#[cfg(test)]
mod tests {
    use super::known;
    use crate::content_shell::SHELL_CHEM_JSON;
    use crate::data::Tier1;

    /// 全部内容都装上时，化工表里不该有缺物品的配方。
    #[test]
    fn every_shell_chem_recipe_has_its_items_with_all_content() {
        let (items, _) = crate::default_items().unwrap();
        let d: Tier1 = serde_json::from_str(SHELL_CHEM_JSON).unwrap();
        let mut unmade = Vec::new();
        for r in &d.fluid_recipes {
            known(r, &items, &mut unmade);
        }
        assert!(unmade.is_empty(), "缺物品的配方：{unmade:?}");
    }

    #[test]
    fn a_recipe_with_a_missing_item_is_named_once() {
        let items = mw_items::ItemRegistry::default();
        let d: Tier1 = serde_json::from_str(SHELL_CHEM_JSON).unwrap();
        let r = d
            .fluid_recipes
            .iter()
            .find(|r| !r.items.is_empty())
            .unwrap();
        let mut unmade = Vec::new();
        assert!(!known(r, &items, &mut unmade));
        assert!(!known(r, &items, &mut unmade));
        assert_eq!(unmade, std::slice::from_ref(&r.key));
    }
}
