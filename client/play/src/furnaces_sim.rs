//! 底座熔炉的熔炼推进与配方匹配逻辑。

use crate::furnaces::{fuel_burn_ms, Furnace, FurnaceStack, FURNACE_INPUTS};
use mw_items::{ItemId, ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};

impl Furnace {
    /// 按模拟时间增量 `dt_ms` 推进熔炼与燃料消耗；返回状态是否发生变化。
    pub fn step(&mut self, items: &ItemRegistry, recipes: &RecipeRegistry, dt_ms: u64) -> bool {
        if dt_ms == 0 {
            return false;
        }
        let before = self.clone();
        let mut remaining = dt_ms;
        while remaining > 0 {
            let matched = self.match_recipe(items, recipes);
            let can_smelt = matched.is_some();
            if self.fuel_left_ms == 0 && (!can_smelt || !self.consume_one_fuel(items)) {
                // 燃料耗尽：保留当前 active_recipe 与 progress_ms 以便续烧。
                if matched.is_none() && !self.active_still_valid(recipes) {
                    self.clear_progress();
                }
                break;
            }
            if let Some((recipe_id, duration_ms)) = matched {
                if self.active_recipe.as_deref() != Some(recipe_id.as_str()) {
                    self.active_recipe = Some(recipe_id);
                    self.progress_ms = 0;
                    self.duration_ms = duration_ms;
                } else {
                    self.duration_ms = duration_ms;
                }
                if self.duration_ms == 0 {
                    self.complete_recipe(items, recipes);
                    continue;
                }
                let need = self.duration_ms.saturating_sub(self.progress_ms);
                let step = remaining.min(self.fuel_left_ms).min(need);
                self.fuel_left_ms -= step;
                self.progress_ms += step;
                remaining -= step;
                if self.progress_ms >= self.duration_ms {
                    self.complete_recipe(items, recipes);
                }
            } else {
                // 没有可熔炼配方，但已点燃的燃料继续烧尽。
                if !self.active_still_valid(recipes) {
                    self.clear_progress();
                }
                let step = remaining.min(self.fuel_left_ms);
                self.fuel_left_ms -= step;
                remaining -= step;
            }
        }
        if self.fuel_left_ms == 0 && !self.active_still_valid(recipes) {
            self.clear_progress();
        }
        *self != before
    }

    fn clear_progress(&mut self) {
        self.active_recipe = None;
        self.progress_ms = 0;
        self.duration_ms = 0;
    }

    fn consume_one_fuel(&mut self, items: &ItemRegistry) -> bool {
        let Some(f) = self.fuel else {
            return false;
        };
        let key = &items.get(ItemId(f.item)).key;
        let Some(burn_ms) = fuel_burn_ms(key) else {
            return false;
        };
        self.fuel = if f.count <= 1 {
            None
        } else {
            Some(FurnaceStack {
                item: f.item,
                count: f.count - 1,
            })
        };
        self.fuel_left_ms = burn_ms;
        self.fuel_max_ms = burn_ms;
        true
    }

    fn active_still_valid(&self, recipes: &RecipeRegistry) -> bool {
        let Some(id) = self.active_recipe.as_deref() else {
            return false;
        };
        let Some(r) = recipes.get(id) else {
            return false;
        };
        if r.station != "furnace" {
            return false;
        }
        match &r.kind {
            Kind::Process { inputs, .. } => has_inputs(&self.inputs, inputs),
            _ => false,
        }
    }

    fn match_recipe(
        &self,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Option<(String, u64)> {
        if let Some(id) = self.active_recipe.as_deref() {
            if let Some(r) = recipes.get(id) {
                if r.station == "furnace" && recipe_fits(self, items, r) {
                    if let Kind::Process { time_ms, .. } = &r.kind {
                        return Some((r.id.clone(), u64::from(*time_ms)));
                    }
                }
            }
        }
        let mut best: Option<(usize, String, u64)> = None;
        for r in recipes.all() {
            if r.station != "furnace" {
                continue;
            }
            let Kind::Process {
                inputs, time_ms, ..
            } = &r.kind
            else {
                continue;
            };
            if !recipe_fits(self, items, r) {
                continue;
            }
            let rank = inputs.len();
            if best.as_ref().is_none_or(|(b_rank, _, _)| rank > *b_rank) {
                best = Some((rank, r.id.clone(), u64::from(*time_ms)));
            }
        }
        best.map(|(_, id, ms)| (id, ms))
    }

    fn complete_recipe(&mut self, items: &ItemRegistry, recipes: &RecipeRegistry) {
        let Some(id) = self.active_recipe.clone() else {
            self.clear_progress();
            return;
        };
        let Some(r) = recipes.get(&id) else {
            self.clear_progress();
            return;
        };
        if let Kind::Process { inputs, .. } = &r.kind {
            if has_inputs(&self.inputs, inputs) && can_accept_output(self.output, items, r) {
                take_inputs(&mut self.inputs, inputs);
                let out_item = r.output.item.0;
                let out_count = r.output.count;
                self.output = Some(match self.output {
                    Some(cur) if cur.item == out_item => FurnaceStack {
                        item: out_item,
                        count: cur.count + out_count,
                    },
                    _ => FurnaceStack {
                        item: out_item,
                        count: out_count,
                    },
                });
            }
        }
        self.clear_progress();
    }
}

fn has_inputs(slots: &[Option<FurnaceStack>; FURNACE_INPUTS], req: &[ItemStack]) -> bool {
    req.iter().all(|need| {
        let have: u32 = slots
            .iter()
            .flatten()
            .filter(|s| s.item == need.item.0)
            .map(|s| s.count)
            .sum();
        have >= need.count
    })
}

fn take_inputs(slots: &mut [Option<FurnaceStack>; FURNACE_INPUTS], req: &[ItemStack]) {
    for need in req {
        let mut left = need.count;
        for slot in slots.iter_mut() {
            if left == 0 {
                break;
            }
            if let Some(s) = slot {
                if s.item == need.item.0 {
                    let take = left.min(s.count);
                    s.count -= take;
                    left -= take;
                    if s.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
    }
}

fn can_accept_output(output: Option<FurnaceStack>, items: &ItemRegistry, r: &Recipe) -> bool {
    let max_stack = items.max_stack(r.output.item);
    match output {
        None => r.output.count <= max_stack,
        Some(cur) => {
            cur.item == r.output.item.0 && cur.count.saturating_add(r.output.count) <= max_stack
        }
    }
}

fn recipe_fits(f: &Furnace, items: &ItemRegistry, r: &Recipe) -> bool {
    match &r.kind {
        Kind::Process { inputs, .. } => {
            !inputs.is_empty()
                && has_inputs(&f.inputs, inputs)
                && can_accept_output(f.output, items, r)
        }
        _ => false,
    }
}
