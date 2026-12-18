use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub id: String,
    pub inputs: Vec<String>,
    pub tools: Vec<String>,
    pub outputs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub craftable: Vec<String>,
    pub items: Vec<String>,
    pub stuck: Vec<String>,
    pub cycles: Vec<Vec<String>>,
}

impl Recipe {
    fn requirements(&self) -> impl Iterator<Item = &String> {
        self.inputs.iter().chain(&self.tools)
    }
}

/// Existence closure. Learn each item once, then notify only recipes that
/// still need it. Inputs and tools are equally necessary and never consumed.
pub fn reach(start_items: &[String], recipes: &[Recipe]) -> Reach {
    let mut known: BTreeSet<_> = start_items.iter().collect();
    let mut waiting: BTreeMap<&String, Vec<usize>> = BTreeMap::new();
    let mut missing = vec![0; recipes.len()];
    let mut ready = VecDeque::new();
    for (i, recipe) in recipes.iter().enumerate() {
        for item in recipe.requirements().filter(|item| !known.contains(*item)) {
            missing[i] += 1;
            waiting.entry(item).or_default().push(i);
        }
        if missing[i] == 0 {
            ready.push_back(i);
        }
    }
    let mut craftable = Vec::new();
    while let Some(i) = ready.pop_front() {
        craftable.push(recipes[i].id.clone());
        for item in &recipes[i].outputs {
            if known.insert(item) {
                for j in waiting.remove(item).unwrap_or_default() {
                    missing[j] -= 1;
                    if missing[j] == 0 {
                        ready.push_back(j);
                    }
                }
            }
        }
    }
    craftable.sort();
    let mut blocked: Vec<_> = recipes
        .iter()
        .zip(missing)
        .filter_map(|(recipe, n)| (n > 0).then_some(recipe))
        .collect();
    blocked.sort_by_key(|r| &r.id);
    let cycles = dependencies(&blocked, &known);
    Reach {
        craftable,
        items: known.into_iter().cloned().collect(),
        stuck: blocked.into_iter().map(|r| r.id.clone()).collect(),
        cycles,
    }
}

/// Report concrete blocked-item loops, excluding items that already have a
/// usable alternative. Order witnesses by first mention in recipe id order.
fn dependencies(blocked: &[&Recipe], known: &BTreeSet<&String>) -> Vec<Vec<String>> {
    let mut ids = BTreeMap::new();
    let mut items = Vec::new();
    for r in blocked {
        for item in r.requirements().chain(&r.outputs) {
            if !known.contains(item) && !ids.contains_key(item) {
                ids.insert(item, items.len());
                items.push(item);
            }
        }
    }
    let mut edges = vec![Vec::new(); items.len()];
    for r in blocked {
        for &i in r.requirements().filter_map(|p| ids.get(p)) {
            edges[i].extend(r.outputs.iter().filter_map(|o| ids.get(o)).copied());
        }
    }
    for row in &mut edges {
        row.sort_unstable();
        row.dedup();
    }
    crate::layers::witnesses(&edges, usize::MAX)
        .into_iter()
        .map(|path| path.into_iter().map(|i| items[i].clone()).collect())
        .collect()
}
