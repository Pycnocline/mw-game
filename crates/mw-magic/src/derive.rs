use crate::essence::{Essence, Spectrum};
use std::collections::BTreeMap;

/// One crafting recipe seen by the derivation. Only consumed inputs are listed:
/// containers, tools and catalysts that come back are left out by the data.
#[derive(Clone, Debug)]
pub struct DeriveRecipe {
    pub id: u32,
    pub output: String,
    pub out_count: u32,
    pub inputs: Vec<(String, u32)>,
    /// The essence the recipe's craft adds.
    pub tag: Essence,
    /// False for dissolving, recycling and copying recipes: never a source.
    pub production: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeriveError {
    /// An item is neither a base material nor produced by any production recipe.
    MissingSource { item: String, needed_by: u32 },
    /// Several production recipes and none chosen (or the chosen one is not one).
    Ambiguous { item: String, recipes: Vec<u32> },
    /// Items that depend on each other, smallest key first.
    Cycle(Vec<String>),
}

/// Spectra of every produced item. `base` holds the hand set spectra, `chosen`
/// names the source recipe where an item has several production recipes.
///
/// A recipe's spectrum is the sum of its inputs, each amount halved (down), then
/// divided by the output count (down), then plus 1 of the recipe's tag. The result
/// does not depend on the order of `recipes` or of the map entries.
pub fn derive_spectra(
    base: &BTreeMap<String, Spectrum>,
    recipes: &[DeriveRecipe],
    chosen: &BTreeMap<String, u32>,
) -> Result<BTreeMap<String, Spectrum>, DeriveError> {
    let mut sources: BTreeMap<&str, Vec<&DeriveRecipe>> = BTreeMap::new();
    for r in recipes.iter().filter(|r| r.production) {
        sources.entry(&r.output).or_default().push(r);
    }
    let mut pick: BTreeMap<&str, &DeriveRecipe> = BTreeMap::new();
    for (item, mut list) in sources {
        list.sort_by_key(|r| r.id);
        let one = match (list.len(), chosen.get(item)) {
            (1, None) => Some(list[0]),
            (_, Some(id)) => list.iter().copied().find(|r| r.id == *id),
            _ => None,
        };
        match one {
            Some(r) => pick.insert(item, r),
            None => {
                let recipes = list.iter().map(|r| r.id).collect();
                return Err(DeriveError::Ambiguous {
                    item: item.into(),
                    recipes,
                });
            }
        };
    }
    let mut done: BTreeMap<String, Spectrum> = base.clone();
    let mut state: BTreeMap<&str, bool> = BTreeMap::new(); // false = on stack
    for item in pick.keys() {
        let mut path = Vec::new();
        visit(item, &pick, &mut done, &mut state, &mut path)?;
    }
    Ok(done
        .into_iter()
        .filter(|(k, _)| !base.contains_key(k))
        .collect())
}

fn visit<'a>(
    item: &'a str,
    pick: &BTreeMap<&'a str, &'a DeriveRecipe>,
    done: &mut BTreeMap<String, Spectrum>,
    state: &mut BTreeMap<&'a str, bool>,
    path: &mut Vec<&'a str>,
) -> Result<(), DeriveError> {
    if done.contains_key(item) {
        return Ok(());
    }
    if state.get(item) == Some(&false) {
        let at = path.iter().position(|p| *p == item).unwrap_or(0);
        let mut ring: Vec<String> = path[at..].iter().map(|s| s.to_string()).collect();
        let min = (0..ring.len()).min_by_key(|&i| &ring[i]).unwrap_or(0);
        ring.rotate_left(min);
        return Err(DeriveError::Cycle(ring));
    }
    let Some(r) = pick.get(item).copied() else {
        let needed_by = path.last().and_then(|p| pick.get(p)).map_or(0, |r| r.id);
        return Err(DeriveError::MissingSource {
            item: item.into(),
            needed_by,
        });
    };
    state.insert(item, false);
    path.push(item);
    let mut sum = Spectrum::default();
    for (name, qty) in &r.inputs {
        visit(name, pick, done, state, path)?;
        if let Some(s) = done.get(name.as_str()) {
            sum.add(s, *qty);
        }
    }
    path.pop();
    state.insert(item, true);
    sum.div(2);
    sum.div(r.out_count);
    sum[r.tag] += 1;
    done.insert(item.to_string(), sum);
    Ok(())
}
