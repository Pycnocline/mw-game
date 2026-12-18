//! Block names for conduits. Every tier is its own block with its own look,
//! so the name tells both the family and the tier.

use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// Highest tier suffix. Matches the material and grid tier range.
pub const MAX_TIER: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    ItemPipe,
    FluidPipe,
    Cable,
}

impl Family {
    pub const ALL: [Family; 3] = [Family::ItemPipe, Family::FluidPipe, Family::Cable];

    fn stem(self) -> &'static str {
        match self {
            Family::ItemPipe => "base:pipe",
            Family::FluidPipe => "base:fluid_pipe",
            Family::Cable => "base:cable",
        }
    }
}

/// `base:pipe_t3` for `(ItemPipe, 3)`.
pub fn block_name(family: Family, tier: u8) -> String {
    format!("{}_t{}", family.stem(), tier)
}

/// Reads a block name. The old unsuffixed names mean tier 0.
pub fn parse(name: &str) -> Option<(Family, u8)> {
    Family::ALL.into_iter().find_map(|f| {
        let rest = name.strip_prefix(f.stem())?;
        if rest.is_empty() {
            return Some((f, 0));
        }
        let tier: u8 = rest.strip_prefix("_t")?.parse().ok()?;
        (tier <= MAX_TIER && rest == format!("_t{tier}")).then_some((f, tier))
    })
}

/// Which registered blocks are conduits, and what each one is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConduitBlocks {
    by_id: BTreeMap<BlockId, (Family, u8)>,
}

impl ConduitBlocks {
    /// Looks up every legal name, so only blocks the pack really defines appear.
    pub fn from_registry(reg: &dyn BlockRegistry) -> Self {
        let mut by_id = BTreeMap::new();
        for f in Family::ALL {
            for tier in 0..=MAX_TIER {
                if let Some(id) = reg.lookup(&block_name(f, tier)) {
                    by_id.insert(id, (f, tier));
                }
            }
            if let Some(id) = reg.lookup(f.stem()) {
                by_id.entry(id).or_insert((f, 0));
            }
        }
        Self { by_id }
    }

    pub fn get(&self, id: BlockId) -> Option<(Family, u8)> {
        self.by_id.get(&id).copied()
    }

    /// Block ids of one family, for `WorldTopology::conduits`.
    pub fn ids(&self, family: Family) -> Vec<BlockId> {
        self.by_id
            .iter()
            .filter(|(_, v)| v.0 == family)
            .map(|(&k, _)| k)
            .collect()
    }
}
