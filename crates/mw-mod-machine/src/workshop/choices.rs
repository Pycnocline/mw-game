//! 稀疏配方倒排表。任一有物品输入的配方只有首项有货才可能成立。
//! 每个桶按原表顺序构建；跨桶仍选全局序号最小的可用配方。
use super::{Content, Machine, Recipe, AUTO_BATCHES};
use mw_world::BlockId;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Choices(BTreeMap<BlockId, Station>);

#[derive(Default)]
struct Station {
    recipes: Vec<Recipe>,
    by_id: BTreeMap<u32, usize>,
    first: BTreeMap<u32, Vec<usize>>,
    no_item: Vec<usize>,
}

impl Choices {
    pub fn new(tables: [&mut Content; 5]) -> Self {
        let mut choices = Self::default();
        for table in tables {
            for (block, recipes) in table.take_recipes() {
                let station = choices.0.entry(block).or_default();
                for recipe in recipes {
                    station.push(recipe);
                }
            }
        }
        choices
    }

    pub fn order(&self, m: &Machine) -> Option<(Recipe, u64)> {
        self.0.get(&m.recipe_block()?)?.select(m)
    }

    /// Every recipe the machine's block can run, in table order.
    pub fn recipes(&self, m: &Machine) -> &[Recipe] {
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .map_or(&[], |s| &s.recipes)
    }

    /// Whether `id` is one of the recipes the machine's block can run.
    pub fn offers(&self, m: &Machine, id: u32) -> bool {
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .is_some_and(|s| s.by_id.contains_key(&id))
    }
}

impl Station {
    fn push(&mut self, recipe: Recipe) {
        let bucket = match recipe.inputs.first() {
            Some(&(id, _)) => self.first.entry(id).or_default(),
            None => &mut self.no_item,
        };
        bucket.push(self.recipes.len());
        self.by_id.entry(recipe.id).or_insert(self.recipes.len());
        self.recipes.push(recipe);
    }

    fn select(&self, m: &Machine) -> Option<(Recipe, u64)> {
        // A pinned recipe the block no longer offers falls back to automatic.
        if let Some(&rank) = m.recipe_choice().and_then(|id| self.by_id.get(&id)) {
            let recipe = &self.recipes[rank];
            let n = fit(m, recipe);
            return (n > 0).then(|| (recipe.clone(), n));
        }
        let mut best = usize::MAX;
        let mut count = 0;
        let mut consider = |candidates: &[usize]| {
            for &rank in candidates {
                if rank >= best {
                    break;
                }
                let n = fit(m, &self.recipes[rank]);
                if n > 0 {
                    best = rank;
                    count = n;
                    break;
                }
            }
        };
        consider(&self.no_item);
        for (item, _) in m.input.stock() {
            if let Some(bucket) = self.first.get(&item) {
                consider(bucket);
            }
        }
        self.recipes.get(best).map(|r| (r.clone(), count))
    }
}

fn fit(m: &Machine, recipe: &Recipe) -> u64 {
    let mut n = AUTO_BATCHES;
    for &(item, k) in &recipe.inputs {
        n = n.min(u64::from(m.input.count(item) / k.max(1)));
        if n == 0 {
            return 0;
        }
    }
    for (i, &(fluid, k)) in recipe.fluids.inputs.iter().enumerate() {
        let Some((id, ml)) = m
            .tanks_in
            .get(i)
            .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
        else {
            return 0;
        };
        if id != fluid {
            return 0;
        }
        n = n.min(u64::from(ml / k.max(1)));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_machine::{Inventory, Mode};
    use mw_power::Port;

    #[test]
    fn sparse_selection_matches_table_order_for_all_subsets() {
        let mut s = Station::default();
        for (id, inputs) in [
            vec![(8, 2), (5, 1)],
            vec![(3, 2)],
            vec![(8, 1)],
            vec![],
            vec![(5, 1)],
        ]
        .into_iter()
        .enumerate()
        {
            s.push(Recipe {
                id: id as u32,
                min_tier: 0,
                inputs,
                outputs: vec![],
                modes: vec![Mode {
                    duration_ms: 1,
                    power: 0,
                }],
                fluids: Default::default(),
            });
        }
        for mut stock in 0..64 {
            let mut m = Machine::new(
                0,
                1,
                Port {
                    node: 0,
                    tier: 0,
                    width: 1,
                    seq: 0,
                },
                Inventory::new(10),
                Inventory::new(10),
            );
            for item in [3, 5, 8] {
                m.input.insert(item, stock % 4);
                stock /= 4;
            }
            let expected = s.recipes.iter().find_map(|r| {
                let n = fit(&m, r);
                (n > 0).then(|| (r.clone(), n))
            });
            assert_eq!(s.select(&m), expected);
        }
    }

    #[test]
    fn mixed_and_fluid_only_candidates_keep_priority_and_limit() {
        let mut station = Station::default();
        for (id, inputs, fluid) in [(0, vec![(2, 2)], 7), (1, vec![], 7), (2, vec![(2, 1)], 8)] {
            station.push(Recipe {
                id,
                min_tier: 0,
                inputs,
                outputs: vec![],
                modes: vec![Mode {
                    duration_ms: 10,
                    power: 1,
                }],
                fluids: mw_machine::FluidIo {
                    inputs: vec![(fluid, 2)],
                    ..Default::default()
                },
            });
        }
        let select = |items, fluid, amount| {
            let mut m = Machine::new(
                0,
                1,
                Port {
                    node: 0,
                    tier: 0,
                    width: 1,
                    seq: 0,
                },
                Inventory::new(50),
                Inventory::new(10),
            )
            .with_tanks(&[5000], &[]);
            m.input.insert(2, items);
            m.tanks_in[0].write().unwrap().fill(fluid, amount).unwrap();
            station.select(&m).map(|(r, n)| (r.id, n))
        };
        assert_eq!(select(7, 7, 10), Some((0, 3)));
        assert_eq!(select(1, 7, 4000), Some((1, 1000)));
        assert_eq!(select(7, 8, 5), Some((2, 2)));
        assert_eq!(select(9, 9, 10), None);
        assert_eq!(select(9, 7, 1), None);
    }
}
