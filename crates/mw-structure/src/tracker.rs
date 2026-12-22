use crate::blueprint::Blueprint;
use crate::check::{check, footprint, Check, Report};
use crate::event::StructureEvent;
use crate::incremental::Grid;
use crate::index::ReachIndex;
use crate::layout::Layout;
use crate::memory::{Memory, Remembered};
use crate::scan::find_blocks;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(crate) struct Tracked {
    pub(crate) blueprint: usize,
    pub(crate) last: Check,
    /// What stood at each position of the footprint when last found formed.
    pub(crate) seen: Vec<BlockId>,
    /// Cell-by-cell results of a large structure, so it is never reread whole.
    pub(crate) grid: Option<Box<Grid>>,
}

/// Follows every controller and rechecks only the structures a block change or a
/// loaded chunk can reach. Nothing here polls; with no events it does no work, and
/// the cost of an event follows the controllers near it, not all of them.
#[derive(Default)]
pub struct Structures {
    pub(crate) blueprints: Vec<Blueprint>,
    /// Per blueprint, set when it is large enough to be followed cell by cell.
    pub(crate) layouts: Vec<Option<Layout>>,
    /// Overrides [`crate::incremental::LARGE`].
    pub(crate) large: Option<usize>,
    /// The first blueprint each controller block belongs to.
    by_block: HashMap<BlockId, usize>,
    pub(crate) tracked: BTreeMap<BlockPos, Tracked>,
    pub(crate) index: ReachIndex,
    /// Blocks of formed structures in chunks that are away.
    pub(crate) memory: Memory,
    /// Chunks some structure reaches into that changed since its last check.
    pub(crate) deferred: BTreeSet<ChunkPos>,
    pub(crate) formed: usize,
    checks: u64,
    changes: u64,
}

impl Structures {
    pub fn add_blueprint(&mut self, bp: Blueprint) -> usize {
        let index = self.blueprints.len();
        for &block in &bp.controllers {
            self.by_block.entry(block).or_insert(index);
        }
        self.index.add_shape(&bp);
        self.layouts.push(Layout::of(&bp, self.large));
        self.blueprints.push(bp);
        index
    }

    pub fn blueprint(&self, index: usize) -> Option<&Blueprint> {
        self.blueprints.get(index)
    }

    /// The last result for the structure with this controller.
    pub fn state(&self, controller: BlockPos) -> Option<&Check> {
        self.tracked.get(&controller).map(|t| &t.last)
    }

    /// Whether some blueprint takes this block as its controller.
    pub fn is_controller(&self, block: BlockId) -> bool {
        self.by_block.contains_key(&block)
    }

    /// The blueprint the controller at `controller` is followed with.
    pub fn blueprint_of(&self, controller: BlockPos) -> Option<&Blueprint> {
        let tracked = self.tracked.get(&controller)?;
        self.blueprints.get(tracked.blueprint)
    }

    /// Controllers being followed, in position order.
    pub fn controllers(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.tracked.keys().copied()
    }

    /// How many controllers are being followed.
    pub fn tracked_count(&self) -> usize {
        self.tracked.len()
    }

    /// How many of them are complete right now.
    pub fn formed_count(&self) -> usize {
        self.formed
    }

    /// How many full checks have run, for tests and tuning.
    pub fn checks_run(&self) -> u64 {
        self.checks
    }

    /// How many [`StructureEvent`]s have been sent. While this stays the same, no
    /// controller was added or removed and no result changed.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub(crate) fn blueprint_for(&self, block: BlockId) -> Option<usize> {
        self.by_block.get(&block).copied()
    }

    pub(crate) fn send(&mut self, event: StructureEvent, out: &mut Vec<StructureEvent>) {
        self.changes += 1;
        out.push(event);
    }

    pub(crate) fn recheck(
        &mut self,
        world: &dyn BlockAccess,
        pos: BlockPos,
        out: &mut Vec<StructureEvent>,
    ) {
        let Some(t) = self.tracked.get_mut(&pos) else {
            return;
        };
        self.checks += 1;
        if self.layouts[t.blueprint].is_some() {
            return self.recheck_cells(world, pos, out);
        }
        let bp = &self.blueprints[t.blueprint];
        let world = &Remembered {
            world,
            memory: &self.memory,
        };
        let now = check(bp, pos, world);
        t.seen.clear();
        if let Check::Formed(f) = &now {
            let cells = footprint(bp, pos, f.facing, f.segments);
            t.seen.extend(cells.filter_map(|p| world.block(p)));
        }
        if t.last != now {
            self.settle(pos, now, out);
        }
    }

    /// Start following the controller at `pos` if its block belongs to a
    /// blueprint. The first result is sent as an event. True if it is new.
    fn adopt(
        &mut self,
        world: &dyn BlockAccess,
        pos: BlockPos,
        out: &mut Vec<StructureEvent>,
    ) -> bool {
        let block = self.view(world).block(pos);
        let Some(blueprint) = block.and_then(|b| self.blueprint_for(b)) else {
            return false;
        };
        if self.tracked.contains_key(&pos) {
            return false;
        }
        // A placeholder that differs from any real result, so the first check reports.
        let last = Check::Broken(Report {
            facing: crate::Facing::North,
            segments: u32::MAX,
            total: 0,
            issues: vec![],
        });
        self.track(pos, blueprint, last);
        self.recheck(world, pos, out);
        true
    }

    /// Follow `pos` from a given last result. It must not be followed already.
    pub(crate) fn track(&mut self, pos: BlockPos, blueprint: usize, last: Check) {
        self.formed += usize::from(matches!(last, Check::Formed(_)));
        let seen = Vec::new();
        let new = Tracked {
            blueprint,
            last,
            seen,
            grid: None,
        };
        self.tracked.insert(pos, new);
        self.index.insert((pos, blueprint));
    }

    /// Stop following `pos` if `block`, now there, is not a controller of its
    /// blueprint. True if it was dropped.
    fn drop_replaced(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        out: &mut Vec<StructureEvent>,
    ) -> bool {
        let Some(t) = self.tracked.get(&pos) else {
            return false;
        };
        if self.blueprint_for(block) == Some(t.blueprint) {
            return false;
        }
        self.index.remove((pos, t.blueprint));
        self.formed -= usize::from(matches!(t.last, Check::Formed(_)));
        self.tracked.remove(&pos);
        self.send(StructureEvent::Removed { controller: pos }, out);
        true
    }

    /// Apply block changes. Each affected structure is checked once, however many
    /// of its blocks changed. Chunk events are ignored here; pass those to
    /// [`Self::on_chunks_loaded`] and [`Self::on_chunk_unloaded`].
    pub fn on_events(
        &mut self,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        let mut dirty: BTreeSet<BlockPos> = BTreeSet::new();
        // Checked against this same world already, so another check cannot differ.
        let mut fresh: BTreeSet<BlockPos> = BTreeSet::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            if world.block(pos).is_none() {
                self.memory.amend(pos, new);
            }
            if self.drop_replaced(pos, new, &mut out) {
                dirty.remove(&pos);
                fresh.remove(&pos);
            }
            let reached: Vec<BlockPos> = self.index.reaching(pos).collect();
            self.note_cell(&reached, pos);
            dirty.extend(reached);
            dirty.extend(self.index.missing_near(&self.deferred, pos));
            if self.adopt(world, pos, &mut out) {
                fresh.insert(pos);
            }
        }
        for c in dirty.difference(&fresh) {
            self.recheck(world, *c, &mut out);
        }
        out
    }

    /// One chunk came in: the same as [`Self::on_chunks_loaded`] with just it.
    pub fn on_chunk_loaded(&mut self, world: &dyn BlockAccess, c: ChunkPos) -> Vec<StructureEvent> {
        self.on_chunks_loaded(world, &[c])
    }

    /// Chunks came in. Follows the controllers in them, then rechecks the
    /// structures that reach into them or into a chunk deferred since the last
    /// call, once each. Cells in chunks that are away count as what was last there,
    /// see [`Self::on_chunk_unloaded`]. A controller that is away and was never part
    /// of a formed structure keeps its last result until its chunk returns.
    pub fn on_chunks_loaded(
        &mut self,
        world: &dyn BlockAccess,
        chunks: &[ChunkPos],
    ) -> Vec<StructureEvent> {
        if chunks.is_empty() {
            return Vec::new();
        }
        for &chunk in chunks {
            if world.block(chunk.origin()).is_some() {
                self.memory.forget(chunk);
            }
        }
        let mut stale: BTreeSet<BlockPos> = BTreeSet::new();
        for chunk in std::mem::take(&mut self.deferred).iter().chain(chunks) {
            stale.extend(self.index.touching(*chunk));
            self.note_chunk(*chunk);
        }
        let mut out = Vec::new();
        for &chunk in chunks {
            out.extend(self.scan_chunk(world, chunk));
        }
        let mut dirty = Vec::new();
        for c in stale {
            let Some(block) = self.view(world).block(c) else {
                continue;
            };
            if self.drop_replaced(c, block, &mut out) {
                self.adopt(world, c, &mut out);
            } else {
                dirty.push(c);
            }
        }
        for c in dirty {
            self.recheck(world, c, &mut out);
        }
        out
    }

    /// Look through a loaded chunk for controllers not yet followed.
    pub fn scan_chunk(&mut self, world: &dyn BlockAccess, chunk: ChunkPos) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        for pos in find_blocks(world, chunk, |b| self.by_block.contains_key(&b)) {
            self.adopt(world, pos, &mut out);
        }
        out
    }
}
