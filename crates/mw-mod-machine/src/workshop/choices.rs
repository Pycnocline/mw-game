//! 稀疏配方倒排表。任一有物品输入的配方只有首项有货才可能成立。
//! 每个桶按原表顺序构建；跨桶仍选全局序号最小的可用配方。
use super::{Content, Machine, Recipe, AUTO_BATCHES};
use mw_world::BlockId;
use std::collections::{BTreeMap, BTreeSet};

/// 默认配方的编号：输出物品命中 `mw_content::DefaultRecipes` 的配方，编号即配方表序号。
pub(super) fn default_ids(
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> Result<BTreeSet<u32>, String> {
    let marks = mw_content::DefaultRecipes::builtin()?;
    Ok(recipes
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| marks.is_default_output(&items.get(r.output.item).key))
        .map(|(i, _)| i as u32)
        .collect())
}

#[derive(Default)]
pub(super) struct Choices(BTreeMap<BlockId, Station>);

#[derive(Default)]
struct Station {
    recipes: Vec<Recipe>,
    by_id: BTreeMap<u32, usize>,
    first: BTreeMap<u32, Vec<usize>>,
    no_item: Vec<usize>,
    /// 登记为默认的配方在 `recipes` 里的序号。
    defaults: BTreeSet<usize>,
    /// 同一种首料里有默认配方时，其余配方不参与自动选择（仍可手动选中）。
    shadowed: BTreeSet<usize>,
}

impl Choices {
    /// `defaults` 是默认配方的编号：同一种首料有默认配方时，自动只做默认那条。
    pub fn new(tables: [&mut Content; 5], defaults: &BTreeSet<u32>) -> Self {
        let mut choices = Self::default();
        for table in tables {
            for (block, recipes) in table.take_recipes() {
                let station = choices.0.entry(block).or_default();
                for recipe in recipes {
                    let rank = station.recipes.len();
                    if defaults.contains(&recipe.id) {
                        station.defaults.insert(rank);
                    }
                    station.push(recipe);
                }
            }
        }
        for station in choices.0.values_mut() {
            station.shadow();
        }
        choices
    }

    /// 机器所在方块上，以 `item` 为首料时自动加工会选的配方：有默认配方取默认，否则取表里第一条。
    pub fn default_for(&self, m: &Machine, item: u32) -> Option<u32> {
        let station = self.0.get(&m.recipe_block()?)?;
        station
            .first
            .get(&item)?
            .iter()
            .find(|r| !station.shadowed.contains(r))
            .map(|&r| station.recipes[r].id)
    }

    pub fn order(&self, m: &Machine) -> Option<(Recipe, u64)> {
        self.0.get(&m.recipe_block()?)?.select(m)
    }

    /// 诊断时可考虑的配方：指定的那条可以是任意一条，自动时不含被默认配方盖住的。
    pub fn candidates<'a>(&'a self, m: &Machine) -> impl Iterator<Item = &'a Recipe> {
        let pinned = m.recipe_choice();
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .into_iter()
            .flat_map(move |s| {
                let open = move |rank: &usize, r: &Recipe| {
                    pinned == Some(r.id) || !s.shadowed.contains(rank)
                };
                s.recipes
                    .iter()
                    .enumerate()
                    .filter(move |(rank, r)| open(rank, r))
                    .map(|(_, r)| r)
            })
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

    fn shadow(&mut self) {
        for bucket in self.first.values() {
            if let Some(d) = bucket.iter().find(|r| self.defaults.contains(r)) {
                self.shadowed
                    .extend(bucket.iter().copied().filter(|r| r != d));
            }
        }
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
                if self.shadowed.contains(&rank) {
                    continue;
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
    let mut n = AUTO_BATCHES.saturating_mul(u64::from(m.bulk()));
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
    // 订单取整批数：零头订单会让成批机器隔一批只开半批。不足一批时照实下。
    let bulk = u64::from(m.bulk());
    if n > bulk {
        n -= n % bulk;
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
