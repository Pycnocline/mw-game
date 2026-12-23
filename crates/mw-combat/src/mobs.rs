use crate::{check_drops, DropRule, GuardLink};
use serde::Deserialize;
use std::collections::BTreeSet;

pub const MOBS_JSON: &str = include_str!("../data/mobs.json");
pub const HOSTILE_SPAWN_MAX_LIGHT: u8 = 3;
pub fn can_spawn_hostile(light: u8) -> bool {
    light <= HOSTILE_SPAWN_MAX_LIGHT
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    Leap,
    Ranged,
    Dash,
    Pack,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MobKind {
    pub id: String,
    pub tier: u8,
    /// 击退抗性（千分比 `0..=1000`），缺省为 `0`。
    #[serde(default)]
    pub knockback_resistance_permille: u16,
    pub variants: Vec<Variant>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub id: String,
    pub ability: Ability,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MobTable {
    pub kinds: Vec<MobKind>,
    #[serde(default)]
    pub guard_links: Vec<GuardLink>,
    #[serde(default)]
    pub drops: Vec<DropRule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataError {
    Invalid(String),
    MissingAlternative(String),
    MainlineOnly(String),
}
impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(msg) => f.write_str(msg),
            Self::MissingAlternative(id) => write!(f, "no noncombat source for {id}"),
            Self::MainlineOnly(id) => write!(f, "progression requires combat for {id}"),
        }
    }
}
impl std::error::Error for DataError {}
impl MobTable {
    pub fn from_json(text: &str) -> Result<Self, DataError> {
        let table: Self =
            serde_json::from_str(text).map_err(|e| DataError::Invalid(e.to_string()))?;
        let mut ids = BTreeSet::new();
        for kind in &table.kinds {
            if kind.id.is_empty()
                || !ids.insert(&kind.id)
                || kind.variants.len() != 3
                || kind.knockback_resistance_permille > 1_000
            {
                return Err(DataError::Invalid(format!("invalid mob {}", kind.id)));
            }
            let mut abilities = BTreeSet::new();
            for v in &kind.variants {
                if v.id.is_empty() || !ids.insert(&v.id) || !abilities.insert(v.ability) {
                    return Err(DataError::Invalid(format!("invalid variant {}", v.id)));
                }
            }
        }
        let mut blocks = BTreeSet::new();
        for link in &table.guard_links {
            if link.block.is_empty() || link.creature.is_empty() || !blocks.insert(&link.block) {
                return Err(DataError::Invalid(format!(
                    "invalid guard link {}",
                    link.block
                )));
            }
        }
        if let Some(err) = check_drops(&table.drops).into_iter().next() {
            return Err(err);
        }
        Ok(table)
    }
    pub fn kind(&self, id: &str) -> Option<&MobKind> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// 按生物或其变体标识查询击退抗性（千分比 `0..=1000`），未知标识返回 `0`。
    pub fn knockback_resistance(&self, id: &str) -> u16 {
        self.kinds
            .iter()
            .find(|k| k.id == id || k.variants.iter().any(|v| v.id == id))
            .map_or(0, |k| k.knockback_resistance_permille)
    }
}
