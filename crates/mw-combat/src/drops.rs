use crate::DataError;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropRule {
    pub item: String,
    pub from: Vec<String>,
    pub noncombat: Vec<String>,
}
impl DropRule {
    fn has_alternative(&self) -> bool {
        self.noncombat.iter().any(|name| !name.trim().is_empty())
    }
}
pub fn check_drops(rules: &[DropRule]) -> Vec<DataError> {
    rules
        .iter()
        .filter(|r| !r.has_alternative())
        .map(|r| DataError::MissingAlternative(r.item.clone()))
        .collect()
}
pub fn check_mainline(required: &[&str], rules: &[DropRule]) -> Vec<DataError> {
    let mut blocked = BTreeSet::new();
    for &id in required {
        let matches = rules.iter().filter(|r| r.item == id);
        if matches.clone().any(|r| !r.from.is_empty())
            && !matches.clone().any(DropRule::has_alternative)
        {
            blocked.insert(id);
        }
    }
    blocked
        .into_iter()
        .map(|id| DataError::MainlineOnly(id.to_owned()))
        .collect()
}
