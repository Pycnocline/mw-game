//! 机器窗口的配方选项：把配方的输入输出摆成按钮上的短名与悬停说明。

use mw_items::{ItemId, ItemRegistry};
use mw_ui::i18n::item_def_name;
use mw_ui::machine_recipe::{RecipeOption, RecipePick};

/// 一条配方：编号、输入与产出（物品编号与件数）。
pub type RecipeRow = (u32, Vec<(ItemId, u32)>, Vec<(ItemId, u32)>);

fn list(items: &ItemRegistry, stacks: &[(ItemId, u32)]) -> String {
    let named = |&(id, n): &(ItemId, u32)| format!("{} ×{n}", item_def_name(items.get(id)));
    stacks.iter().map(named).collect::<Vec<_>>().join(" + ")
}

/// 由配方行建立选项；没有配方时为 `None`，窗口上就没有配方按钮。
pub fn recipe_pick(
    items: &ItemRegistry,
    rows: impl IntoIterator<Item = RecipeRow>,
    current: Option<u32>,
) -> Option<RecipePick> {
    let options: Vec<_> = rows
        .into_iter()
        .filter(|(_, _, outputs)| outputs.iter().all(|(id, _)| (id.0 as usize) < items.len()))
        .filter(|(_, inputs, _)| inputs.iter().all(|(id, _)| (id.0 as usize) < items.len()))
        .map(|(id, inputs, outputs)| RecipeOption {
            id,
            label: outputs
                .first()
                .map_or_else(|| format!("#{id}"), |(o, _)| item_def_name(items.get(*o))),
            tip: format!("{} → {}", list(items, &inputs), list(items, &outputs)),
            inputs,
            outputs,
        })
        .collect();
    (!options.is_empty()).then_some(RecipePick { options, current })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_the_main_product_and_tips_show_the_whole_recipe() {
        let items = ItemRegistry::from_json(
            r#"{"items":[{"key":"ingot","name":"锭","category":"other"},{"key":"gear","name":"齿轮","category":"other"}]}"#,
        )
        .unwrap();
        let (ingot, gear) = (items.id("ingot").unwrap(), items.id("gear").unwrap());
        let pick = recipe_pick(&items, [(3, vec![(ingot, 2)], vec![(gear, 1)])], Some(3)).unwrap();
        assert_eq!(pick.options[0].label, "齿轮");
        assert_eq!(pick.options[0].tip, "锭 ×2 → 齿轮 ×1");
        assert_eq!(pick.current, Some(3));
        assert!(recipe_pick(&items, [], None).is_none());
        assert!(recipe_pick(&items, [(1, vec![(ItemId(99), 1)], vec![])], None).is_none());
    }
}
