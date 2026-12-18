//! Conduit tags: which line a conduit cell belongs to, and what each line
//! accepts. Tag 0 means untagged and is an ordinary line of its own.

use crate::conduit::{ConduitBlocks, Family};
use crate::route::{Arbiter, RoundRobin, Topology};
use crate::{Cell, ItemId};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};
use std::collections::BTreeMap;

pub type Tag = u16;
/// Longest item whitelist a tag may carry.
pub const MAX_FILTER: usize = 6;

/// Tag of every tagged conduit cell. Untagged cells are not stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagMap {
    tags: BTreeMap<BlockPos, Tag>,
}

impl TagMap {
    pub fn tag_at(&self, pos: BlockPos) -> Tag {
        self.tags.get(&pos).copied().unwrap_or(0)
    }

    /// Sets a tag. Setting 0 clears it. Returns true when something changed.
    pub fn set(&mut self, pos: BlockPos, tag: Tag) -> bool {
        let old = self.tag_at(pos);
        if tag == 0 {
            self.tags.remove(&pos);
        } else {
            self.tags.insert(pos, tag);
        }
        old != tag
    }

    /// The block was removed or replaced: its tag goes with it.
    pub fn remove(&mut self, pos: BlockPos) {
        self.tags.remove(&pos);
    }

    /// Tagged cells of one chunk in a stable order, for saving or drawing.
    pub fn chunk_entries(&self, chunk: ChunkPos) -> Vec<(BlockPos, Tag)> {
        self.tags
            .iter()
            .filter(|(p, _)| p.chunk() == chunk)
            .map(|(&p, &t)| (p, t))
            .collect()
    }

    /// Every entry, ascending by position.
    pub fn entries(&self) -> impl Iterator<Item = (BlockPos, Tag)> + '_ {
        self.tags.iter().map(|(&p, &t)| (p, t))
    }

    /// Replaces one chunk's entries, as when it is loaded.
    pub fn load_chunk(&mut self, chunk: ChunkPos, entries: &[(BlockPos, Tag)]) {
        self.tags.retain(|p, _| p.chunk() != chunk);
        for &(p, t) in entries {
            if t != 0 && p.chunk() == chunk {
                self.tags.insert(p, t);
            }
        }
    }
}

/// What one tag accepts and how urgent it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagRules {
    /// Empty means every item.
    pub filter: Vec<ItemId>,
    pub priority: u8,
}

#[derive(Clone, Debug, Default)]
pub struct TagTable {
    rules: BTreeMap<Tag, TagRules>,
}

impl TagTable {
    /// Sets a tag's rules. A filter longer than [`MAX_FILTER`] is refused.
    pub fn set(&mut self, tag: Tag, rules: TagRules) -> bool {
        if rules.filter.len() > MAX_FILTER {
            return false;
        }
        self.rules.insert(tag, rules);
        true
    }

    pub fn accepts(&self, tag: Tag, item: ItemId) -> bool {
        self.rules
            .get(&tag)
            .is_none_or(|r| r.filter.is_empty() || r.filter.contains(&item))
    }

    pub fn priority(&self, tag: Tag) -> u8 {
        self.rules.get(&tag).map_or(0, |r| r.priority)
    }
}

/// Round robin among the highest priority requesters. Requester ids are tags.
#[derive(Clone, Debug, Default)]
pub struct PriorityArbiter {
    pub table: TagTable,
    pub rotation: RoundRobin,
}

impl Arbiter for PriorityArbiter {
    fn pick(&mut self, ready: &[u32]) -> u32 {
        let top = ready
            .iter()
            .map(|&r| self.table.priority(r as Tag))
            .max()
            .unwrap_or(0);
        let tier: Vec<u32> = ready
            .iter()
            .copied()
            .filter(|&r| self.table.priority(r as Tag) == top)
            .collect();
        self.rotation.pick(&tier)
    }
}

/// Connectivity of one route query. Conduits join when they are the same
/// family and carry the same tag. `endpoints` (chests, tanks, machines) take
/// any tag and end a line: a route may start or finish at one, but never
/// passes through it, so an endpoint does not merge two lines.
pub struct TaggedTopology<'a, W: BlockAccess> {
    pub world: &'a W,
    pub blocks: &'a ConduitBlocks,
    pub tags: &'a TagMap,
    pub endpoints: &'a [BlockId],
    /// Where the query starts. Only this cell may be an endpoint with exits.
    pub origin: Cell,
}

fn pos(c: Cell) -> BlockPos {
    BlockPos::new(c[0], c[1], c[2])
}

impl<W: BlockAccess> TaggedTopology<'_, W> {
    pub fn conduit(&self, c: Cell) -> Option<(Family, Tag)> {
        let id = self.world.block(pos(c))?;
        let (family, _) = self.blocks.get(id)?;
        Some((family, self.tags.tag_at(pos(c))))
    }

    fn endpoint(&self, c: Cell) -> bool {
        self.world
            .block(pos(c))
            .is_some_and(|b| self.endpoints.contains(&b))
    }
}

impl<W: BlockAccess> Topology for TaggedTopology<'_, W> {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>) {
        let here = self.conduit(cell);
        if here.is_none() && !(self.endpoint(cell) && cell == self.origin) {
            return;
        }
        for (axis, step) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
            let mut n = cell;
            n[axis] += step;
            let ok = match (here, self.conduit(n)) {
                (Some(a), Some(b)) => a == b,
                (None, Some(_)) => true,
                (Some(_), None) => self.endpoint(n),
                (None, None) => false,
            };
            if ok {
                out.push(n);
            }
        }
    }
}
