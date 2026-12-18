use crate::{Action, Cond, Recipes, Rule, RuleError, MAX_RULES_PER_BASE};
use std::collections::{BTreeMap, BTreeSet};

/// Rule IDs are global (skip reports identify a rule by ID alone). Item
/// dependencies, including those of currently disabled rules, are local.
pub fn validate(existing: &[Rule], new: &Rule, recipes: &dyn Recipes) -> Result<(), RuleError> {
    let same_base = existing.iter().filter(|r| r.base == new.base);
    if existing.iter().any(|r| r.id == new.id) {
        return Err(RuleError::DuplicateId);
    }
    let groups = groups(same_base.chain([new]))?;
    for rules in groups.values() {
        check_edges(rules, recipes)?;
    }
    Ok(())
}

pub(super) fn groups<'a>(
    rules: impl Iterator<Item = &'a Rule>,
) -> Result<BTreeMap<u32, Vec<&'a Rule>>, RuleError> {
    let mut ids = BTreeSet::new();
    let mut bases: BTreeMap<u32, Vec<&Rule>> = BTreeMap::new();
    for r in rules {
        if !ids.insert(r.id) {
            return Err(RuleError::DuplicateId);
        }
        let group = bases.entry(r.base).or_default();
        if group.len() == MAX_RULES_PER_BASE {
            return Err(RuleError::TooMany);
        }
        if r.cooldown_ms < 60_000 {
            return Err(RuleError::BadCooldown);
        }
        if r.daily_budget == 0 {
            return Err(RuleError::BadBudget);
        }
        match r.then.len() {
            0 => return Err(RuleError::NoActions),
            1..=3 => {}
            _ => return Err(RuleError::TooManyActions),
        }
        group.push(r);
    }
    for group in bases.values_mut() {
        group.sort_by_key(|r| r.id);
    }
    Ok(bases)
}

pub(super) fn check_edges(rules: &[&Rule], recipes: &dyn Recipes) -> Result<(), RuleError> {
    let mut graph = vec![Vec::new(); rules.len()];
    for (from, source) in rules.iter().enumerate() {
        let mut consumed = BTreeSet::new();
        let mut produced = BTreeSet::new();
        for a in &source.then {
            if let Action::PlaceOrder { recipe, .. } = a {
                let unknown = || RuleError::UnknownRecipe(recipe.clone());
                consumed.extend(recipes.inputs(recipe).ok_or_else(unknown)?);
                produced.extend(recipes.outputs(recipe).ok_or_else(unknown)?);
            }
        }
        for (to, target) in rules.iter().enumerate() {
            let linked = match &target.when {
                Cond::StockBelow { item, .. } => consumed.contains(item),
                Cond::StockAbove { item, .. } => produced.contains(item),
                _ => false,
            };
            if linked && from != to {
                graph[from].push(to);
            }
        }
    }
    let mut seen = vec![false; rules.len()];
    for root in 0..rules.len() {
        if let Some(mut path) = visit(root, &graph, &mut seen, &mut Vec::new()) {
            let first = path.iter().enumerate().min_by_key(|(_, v)| *v).unwrap().0;
            path.rotate_left(first);
            return Err(RuleError::Cycle(
                path.into_iter().map(|i| rules[i].id).collect(),
            ));
        }
    }
    Ok(())
}

/// A path has at most MAX_RULES_PER_BASE nodes. A repeated active node closes
/// a real cycle; discard the unrelated prefix before reporting.
fn visit(
    node: usize,
    graph: &[Vec<usize>],
    seen: &mut [bool],
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    if seen[node] {
        return path
            .iter()
            .position(|&i| i == node)
            .map(|start| path[start..].to_vec());
    }
    seen[node] = true;
    path.push(node);
    for &child in &graph[node] {
        if let Some(cycle) = visit(child, graph, seen, path) {
            return Some(cycle);
        }
    }
    path.pop();
    None
}
