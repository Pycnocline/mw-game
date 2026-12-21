//! The wide route node: slot kits and the later modules.

use crate::logistics_routed_pipes::Module;
use crate::supply::{Sink, Source};

/// Module slots of a node without kits.
pub const BASE_SLOTS: usize = 2;
/// Most slot kits one node takes.
pub const SLOT_KITS_MAX: usize = 2;

/// Items one extract action sends at tier 0 to 2: 4, 16, 64.
pub fn extract_batch(tier: u8) -> Option<u32> {
    (tier <= 2).then(|| 4 << (2 * u32::from(tier)))
}

/// A module in a wide node: a base module or one of the later ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plug {
    /// A module of the base node (receive, supply, maintain, desk).
    Core(Module),
    /// Pushes matching items toward receivers, `extract_batch(tier)` a time.
    Extract {
        /// Tier 0 to 2.
        tier: u8,
        /// Items it sends; empty sends every item.
        whitelist: Vec<u32>,
    },
    /// Tidies a container: sends each kind to its nearest receiver.
    Sweep,
    /// Last resort for cargo no receiver wants.
    Terminus {
        /// Items it holds at most.
        capacity: u32,
    },
}

/// Why a plug or a kit was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeError {
    /// All slots are taken.
    SlotsFull,
    /// Both slot kits are fitted already.
    KitsFull,
    /// The extract tier is above 2.
    BadTier,
}

/// A route node that takes slot kits: 2 slots, +1 per kit, 4 at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WideNode {
    /// Stable node id, used as the sink or source id.
    pub id: u32,
    kits: usize,
    plugs: Vec<Plug>,
}

impl WideNode {
    /// An empty node without kits.
    pub fn new(id: u32) -> Self {
        Self {
            id,
            kits: 0,
            plugs: Vec::new(),
        }
    }

    /// Fits one slot kit.
    pub fn add_kit(&mut self) -> Result<(), NodeError> {
        if self.kits >= SLOT_KITS_MAX {
            return Err(NodeError::KitsFull);
        }
        self.kits += 1;
        Ok(())
    }

    /// Slots now: [`BASE_SLOTS`] plus one per kit.
    pub fn slots(&self) -> usize {
        BASE_SLOTS + self.kits
    }

    /// Plugs a module in.
    pub fn insert(&mut self, plug: Plug) -> Result<(), NodeError> {
        if matches!(plug, Plug::Extract { tier, .. } if tier > 2) {
            return Err(NodeError::BadTier);
        }
        if self.plugs.len() >= self.slots() {
            return Err(NodeError::SlotsFull);
        }
        self.plugs.push(plug);
        Ok(())
    }

    /// Plugs in plug-in order.
    pub fn plugs(&self) -> &[Plug] {
        &self.plugs
    }

    /// Best receive priority for `item` among the base receive modules.
    pub fn receive_priority(&self, item: u32) -> Option<u32> {
        self.plugs
            .iter()
            .filter_map(|p| match p {
                Plug::Core(Module::Receive { item: i, priority })
                    if i.is_none_or(|i| i == item) =>
                {
                    Some(*priority)
                }
                _ => None,
            })
            .max()
    }

    /// This node as a sink for `item`; `None` when no receive module wants it.
    pub fn sink(&self, item: u32, room: u32, in_flight: u32, cost: u64) -> Option<Sink> {
        Some(Sink {
            id: self.id,
            priority: self.receive_priority(item)?,
            cost,
            room,
            in_flight,
        })
    }

    /// This node as a source for requests: only supply modules offer, the
    /// extract module pushes by itself and never answers a request.
    pub fn source(&self, item: u32, have: u32, committed: u32, cost: u64) -> Option<Source> {
        let reserve = self
            .plugs
            .iter()
            .filter_map(|p| match p {
                Plug::Core(Module::Supply { whitelist, reserve })
                    if whitelist.is_empty() || whitelist.contains(&item) =>
                {
                    Some(*reserve)
                }
                _ => None,
            })
            .min()?;
        Some(Source {
            id: self.id,
            cost,
            have,
            reserve,
            committed,
        })
    }

    /// What the extract modules send out of a container holding `contents`
    /// (item, count). Each module sends up to its batch in total, in item
    /// order, only items on its whitelist and only up to `wanted(item)`
    /// (what receivers can take). Returns (item, count) pairs.
    pub fn extract_plan(
        &self,
        contents: &[(u32, u32)],
        wanted: &dyn Fn(u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let mut left: Vec<(u32, u32)> = contents.to_vec();
        left.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for p in &self.plugs {
            let Plug::Extract { tier, whitelist } = p else {
                continue;
            };
            let mut budget = extract_batch(*tier).unwrap_or(0);
            for (item, have) in left.iter_mut() {
                if budget == 0 {
                    break;
                }
                if !(whitelist.is_empty() || whitelist.contains(item)) {
                    continue;
                }
                let sent: u32 = out.iter().filter(|o| o.0 == *item).map(|o| o.1).sum();
                let n = budget.min(*have).min(wanted(*item).saturating_sub(sent));
                if n > 0 {
                    *have -= n;
                    budget -= n;
                    out.push((*item, n));
                }
            }
        }
        out
    }
}
