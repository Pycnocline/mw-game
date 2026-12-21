//! 熔炉的熔炼推进与配方匹配：单机与服务端共用的一份规则。
//!
//! 只依赖游戏时间的整数毫秒增量。推进按事件切分，所以把一段时间拆成多次推进与一次推进
//! 得到相同的结果；服务端据此按需补算（见 [`Containers::advance_furnace`]）。

use crate::{
    fuel_burn_ms, Burn, Chest, Containers, FURNACE_FUEL_SLOT, FURNACE_INPUTS, FURNACE_OUTPUT_SLOT,
    FURNACE_SLOTS,
};
use mw_items::{ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};

type Slots = [Option<ItemStack>];

/// 按游戏时间增量 `dt_ms` 推进熔炉：消耗燃料、推进熔炼、产出成品。返回状态是否变化。
/// `slots` 至少四格（两输入、燃料、输出）。
pub fn step_furnace(
    slots: &mut Slots,
    burn: &mut Burn,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    dt_ms: u64,
) -> bool {
    if dt_ms == 0 || slots.len() < FURNACE_SLOTS {
        return false;
    }
    let before = (slots[..FURNACE_SLOTS].to_vec(), burn.clone());
    let mut remaining = dt_ms;
    while remaining > 0 {
        let matched = match_recipe(slots, burn, items, recipes);
        let can_smelt = matched.is_some();
        if burn.fuel_left_ms == 0 && (!can_smelt || !consume_one_fuel(slots, burn, items)) {
            // 燃料耗尽：保留当前配方与进度以便续烧。
            if matched.is_none() && !active_still_valid(slots, burn, recipes) {
                clear_progress(burn);
            }
            break;
        }
        if let Some((recipe_id, duration_ms)) = matched {
            if burn.recipe.as_deref() != Some(recipe_id.as_str()) {
                burn.recipe = Some(recipe_id);
                burn.progress_ms = 0;
            }
            burn.duration_ms = duration_ms;
            if burn.duration_ms == 0 {
                complete_recipe(slots, burn, items, recipes);
                continue;
            }
            let need = burn.duration_ms.saturating_sub(burn.progress_ms);
            let step = remaining.min(burn.fuel_left_ms).min(need);
            burn.fuel_left_ms -= step;
            burn.progress_ms += step;
            remaining -= step;
            if burn.progress_ms >= burn.duration_ms {
                complete_recipe(slots, burn, items, recipes);
            }
        } else {
            // 没有可熔炼配方，但已点燃的燃料继续烧尽。
            if !active_still_valid(slots, burn, recipes) {
                clear_progress(burn);
            }
            let step = remaining.min(burn.fuel_left_ms);
            burn.fuel_left_ms -= step;
            remaining -= step;
        }
    }
    if burn.fuel_left_ms == 0 && !active_still_valid(slots, burn, recipes) {
        clear_progress(burn);
    }
    before != (slots[..FURNACE_SLOTS].to_vec(), burn.clone())
}

fn clear_progress(burn: &mut Burn) {
    burn.recipe = None;
    burn.progress_ms = 0;
    burn.duration_ms = 0;
}

fn consume_one_fuel(slots: &mut Slots, burn: &mut Burn, items: &ItemRegistry) -> bool {
    let Some(f) = slots[FURNACE_FUEL_SLOT as usize] else {
        return false;
    };
    if f.data.is_some() || f.count == 0 {
        return false;
    }
    let Some(burn_ms) = fuel_burn_ms(&items.get(f.item).key) else {
        return false;
    };
    slots[FURNACE_FUEL_SLOT as usize] = (f.count > 1).then(|| f.with_count(f.count - 1));
    burn.fuel_left_ms = burn_ms;
    burn.fuel_max_ms = burn_ms;
    true
}

fn active_still_valid(slots: &Slots, burn: &Burn, recipes: &RecipeRegistry) -> bool {
    let Some(r) = burn.recipe.as_deref().and_then(|id| recipes.get(id)) else {
        return false;
    };
    match (&r.kind, r.station.as_str()) {
        (Kind::Process { inputs, .. }, "furnace") => has_inputs(slots, inputs),
        _ => false,
    }
}

fn match_recipe(
    slots: &Slots,
    burn: &Burn,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> Option<(String, u64)> {
    if let Some(r) = burn.recipe.as_deref().and_then(|id| recipes.get(id)) {
        if r.station == "furnace" && recipe_fits(slots, items, r) {
            if let Kind::Process { time_ms, .. } = &r.kind {
                return Some((r.id.clone(), u64::from(*time_ms)));
            }
        }
    }
    let mut best: Option<(usize, String, u64)> = None;
    for r in recipes.all() {
        let Kind::Process {
            inputs, time_ms, ..
        } = &r.kind
        else {
            continue;
        };
        if r.station != "furnace" || !recipe_fits(slots, items, r) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(rank, _, _)| inputs.len() > *rank)
        {
            best = Some((inputs.len(), r.id.clone(), u64::from(*time_ms)));
        }
    }
    best.map(|(_, id, ms)| (id, ms))
}

fn complete_recipe(
    slots: &mut Slots,
    burn: &mut Burn,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) {
    let recipe = burn.recipe.as_deref().and_then(|id| recipes.get(id));
    if let Some(r) = recipe {
        if let Kind::Process { inputs, .. } = &r.kind {
            if has_inputs(slots, inputs) && can_accept_output(slots, items, r) {
                take_inputs(&mut slots[..FURNACE_INPUTS], inputs);
                let out = FURNACE_OUTPUT_SLOT as usize;
                let count = slots[out].map_or(0, |cur| cur.count) + r.output.count;
                slots[out] = Some(r.output.with_count(count));
            }
        }
    }
    clear_progress(burn);
}

fn has_inputs(slots: &Slots, req: &[ItemStack]) -> bool {
    let mut available = [slots[0], slots[1]];
    take_inputs(&mut available, req)
}

fn take_inputs(slots: &mut Slots, req: &[ItemStack]) -> bool {
    for need in req {
        let mut left = need.count;
        for slot in slots.iter_mut() {
            if let Some(s) = slot {
                if s.same_kind(need) {
                    let take = left.min(s.count);
                    s.count -= take;
                    left -= take;
                    if s.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
        if left > 0 {
            return false;
        }
    }
    true
}

fn can_accept_output(slots: &Slots, items: &ItemRegistry, r: &Recipe) -> bool {
    let max_stack = items.max_stack(r.output.item);
    match slots[FURNACE_OUTPUT_SLOT as usize] {
        None => r.output.count <= max_stack,
        Some(cur) => {
            cur.same_kind(&r.output) && r.output.count <= max_stack.saturating_sub(cur.count)
        }
    }
}

fn recipe_fits(slots: &Slots, items: &ItemRegistry, r: &Recipe) -> bool {
    match &r.kind {
        Kind::Process { inputs, .. } => {
            !inputs.is_empty() && has_inputs(slots, inputs) && can_accept_output(slots, items, r)
        }
        _ => false,
    }
}

impl Chest {
    /// 熔炉推进 `dt_ms` 毫秒。箱子或没有变化返回假。
    pub fn advance_furnace(&mut self, recipes: &RecipeRegistry, dt_ms: u64) -> bool {
        let items = self.items().clone();
        match self.burn.as_mut() {
            Some(burn) => step_furnace(&mut self.slots, burn, &items, recipes, dt_ms),
            None => false,
        }
    }
}

impl Containers {
    /// 把 `pos` 处的熔炉推进 `dt_ms` 毫秒。该处不是熔炉或没有变化返回假。不改修订：
    /// 内容变化由读取方按内容核对，推进量由宿主按游戏时间补算。
    pub fn advance_furnace(&mut self, pos: [i32; 3], recipes: &RecipeRegistry, dt_ms: u64) -> bool {
        self.chests
            .get_mut(&pos)
            .is_some_and(|c| c.advance_furnace(recipes, dt_ms))
    }
}
