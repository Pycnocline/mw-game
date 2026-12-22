//! 自动合成器：收到一次信号做一份。单机与服务端只经这里的 [`craft`]。
//!
//! 容器共 10 格：前 9 格是 3×3 合成格，最后一格放成品。合成格里摆出的样子就是配方：
//! 只有每个非空格都至少两件时才动手，做完每格至少留一件做样子，漏斗往里补料时认得该补哪格。

use crate::hopper::HopperWorld;
use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};

/// 合成器方块名。
pub const CRAFTER_BLOCK: &str = "base:crafter";
/// 容器格数。
pub const CRAFTER_SLOTS: usize = 10;
/// 成品格。
pub const CRAFTER_OUTPUT: usize = 9;

/// 做一份。料不够、摆法不成配方或成品格放不下时不动，返回假。
pub fn craft(
    slots: &mut [Option<ItemStack>],
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> bool {
    if slots.len() != CRAFTER_SLOTS {
        return false;
    }
    let mut grid = Grid::new(3, 3);
    for (i, s) in slots.iter().take(CRAFTER_OUTPUT).enumerate() {
        if s.is_some_and(|s| s.count < 2) {
            return false;
        }
        grid.cells.set(i, *s);
    }
    let Some(made) = grid.preview(recipes) else {
        return false;
    };
    let held = match slots[CRAFTER_OUTPUT] {
        None => 0,
        Some(s) if s.same_kind(&made) => s.count,
        Some(_) => return false,
    };
    if held + made.count > items.max_stack(made.item) {
        return false;
    }
    slots[CRAFTER_OUTPUT] = Some(made.with_count(held + made.count));
    for slot in slots.iter_mut().take(CRAFTER_OUTPUT) {
        *slot = slot.map(|s| s.with_count(s.count - 1));
    }
    true
}

/// 让 `pos` 处的合成器做一份；那里不是合成器或做不成时返回假。
pub fn craft_at(
    world: &mut dyn HopperWorld,
    pos: [i32; 3],
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> bool {
    if world.block_name(pos) != Some(CRAFTER_BLOCK) {
        return false;
    }
    let Some(mut slots) = world.slots(pos) else {
        return false;
    };
    let made = craft(&mut slots, items, recipes);
    if made {
        world.set_slots(pos, slots);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemId;

    fn tables() -> (ItemRegistry, RecipeRegistry) {
        let items = ItemRegistry::from_json(
            r#"{"items":[{"key":"log","name":"原木","category":"block"},
                {"key":"plank","name":"木板","category":"block","max_stack":8}]}"#,
        )
        .unwrap();
        let recipes = RecipeRegistry::from_json(
            &items,
            r#"{"recipes":[{"id":"plank","station":"hand","shapeless":["log"],
                "output":{"item":"plank","count":4}}]}"#,
        )
        .unwrap();
        (items, recipes)
    }

    #[test]
    fn keeps_one_of_each_as_the_pattern_and_respects_the_output_limit() {
        let (items, recipes) = tables();
        let mut slots = vec![None; CRAFTER_SLOTS];
        slots[4] = Some(ItemStack::new(ItemId(0), 4));
        assert!(craft(&mut slots, &items, &recipes));
        assert!(craft(&mut slots, &items, &recipes));
        assert_eq!(slots[9].map(|s| s.count), Some(8));
        assert!(!craft(&mut slots, &items, &recipes), "成品格放不下");
        slots[9] = None;
        assert!(craft(&mut slots, &items, &recipes));
        assert_eq!(slots[4].map(|s| s.count), Some(1));
        assert!(!craft(&mut slots, &items, &recipes), "只剩样子");
    }
}
