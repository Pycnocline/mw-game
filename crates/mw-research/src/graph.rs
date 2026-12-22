use std::collections::{BTreeMap, BTreeSet};

pub type Compute = u64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Research {
    pub id: String,
    pub name: String,
    pub cost: Compute,
    pub sample: Option<String>,
    pub requires: Vec<String>,
    pub unlocks: Vec<String>,
    pub min_tier: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    Parse { line: usize, why: &'static str },
    DuplicateId(String),
    UnknownPrereq { id: String, prereq: String },
    Cycle(Vec<String>),
    ZeroCost(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DoneSet(pub(crate) BTreeSet<String>);

impl DoneSet {
    pub fn contains(&self, key: &str) -> bool {
        self.0.contains(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

impl FromIterator<String> for DoneSet {
    fn from_iter<T: IntoIterator<Item = String>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchGraph {
    pub(crate) nodes: BTreeMap<String, Research>,
    pub(crate) unlocks: BTreeMap<String, String>,
    pub(crate) levels: Vec<Vec<String>>,
}

impl ResearchGraph {
    pub fn get(&self, id: &str) -> Option<&Research> {
        self.nodes.get(id)
    }

    pub fn layers(&self) -> Vec<Vec<&str>> {
        self.levels
            .iter()
            .map(|level| level.iter().map(String::as_str).collect())
            .collect()
    }

    /// Standalone research is legal. Expose it for content validation.
    pub fn isolated(&self) -> Vec<&str> {
        let referenced: BTreeSet<_> = self.nodes.values().flat_map(|n| &n.requires).collect();
        self.nodes
            .values()
            .filter(|n| n.requires.is_empty() && !referenced.contains(&n.id))
            .map(|n| n.id.as_str())
            .collect()
    }

    pub fn available(&self, id: &str, done: &DoneSet) -> bool {
        !done.contains(id)
            && self
                .get(id)
                .is_some_and(|n| n.requires.iter().all(|p| done.contains(p)))
    }

    pub fn blocked_by(&self, id: &str, done: &DoneSet) -> Vec<&str> {
        self.get(id)
            .into_iter()
            .flat_map(|n| &n.requires)
            .filter(|p| !done.contains(p))
            .map(String::as_str)
            .collect()
    }

    pub fn needed_for(&self, recipe: &str) -> Option<&str> {
        self.unlocks.get(recipe).map(String::as_str)
    }

    /// Item names behind a `place.<item>` unlock whose research is not finished yet.
    pub fn locked_places(&self, done: &DoneSet) -> Vec<&str> {
        self.unlocks
            .iter()
            .filter(|(_, id)| !done.contains(id))
            .filter_map(|(key, _)| key.strip_prefix("place."))
            .collect()
    }

    /// Only positively identified research unlocks are reported.
    pub fn recipe_unlocked(&self, recipe: &str, done: &DoneSet) -> bool {
        self.needed_for(recipe).is_some_and(|id| done.contains(id))
    }

    pub fn unlocked_recipes(&self, done: &DoneSet) -> Vec<&str> {
        self.unlocks
            .iter()
            .filter(|(_, id)| done.contains(id))
            .map(|(recipe, _)| recipe.as_str())
            .collect()
    }

    /// Take the transitive closure of missing inputs, then apply the stable layer order.
    pub fn path_to(&self, id: &str, done: &DoneSet) -> Vec<&str> {
        let mut pending = vec![id];
        let mut need = BTreeSet::new();
        while let Some(key) = pending.pop() {
            if !done.contains(key) && need.insert(key) {
                if let Some(n) = self.get(key) {
                    pending.extend(n.requires.iter().map(String::as_str));
                }
            }
        }
        self.levels
            .iter()
            .flatten()
            .map(String::as_str)
            .filter(|id| need.contains(id))
            .collect()
    }
}
