//! 底座熔炉的熔炼推进：规则在 `mw-mod-containers` 的 `step_furnace`，单机与服务端共用，
//! 这里只在本地熔炉结构与共用规则的槽位、燃烧状态之间搬运。

use crate::furnaces::{Furnace, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_containers::{step_furnace, Burn};

impl Furnace {
    /// 按模拟时间增量 `dt_ms` 推进熔炼与燃料消耗；返回状态是否发生变化。
    pub fn step(&mut self, items: &ItemRegistry, recipes: &RecipeRegistry, dt_ms: u64) -> bool {
        if dt_ms == 0 {
            return false;
        }
        let mut slots: [_; FURNACE_SLOTS] = std::array::from_fn(|i| self.slot(i));
        let mut burn = Burn {
            fuel_left_ms: self.fuel_left_ms,
            fuel_max_ms: self.fuel_max_ms,
            progress_ms: self.progress_ms,
            duration_ms: self.duration_ms,
            recipe: self.active_recipe.take(),
        };
        let changed = step_furnace(&mut slots, &mut burn, items, recipes, dt_ms);
        self.inputs = [slots[0], slots[1]];
        self.fuel = slots[FURNACE_FUEL_SLOT];
        self.output = slots[FURNACE_OUTPUT_SLOT];
        self.fuel_left_ms = burn.fuel_left_ms;
        self.fuel_max_ms = burn.fuel_max_ms;
        self.progress_ms = burn.progress_ms;
        self.duration_ms = burn.duration_ms;
        self.active_recipe = burn.recipe;
        changed
    }
}
