use crate::blueprint::Blueprint;
use crate::check::{check, Check, Formed, Report};
use crate::index::ReachIndex;
use crate::scan::find_blocks;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A change in a tracked structure. `controller` is the controller's position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructureEvent {
    /// Newly complete.
    Formed {
        controller: BlockPos,
        formed: Formed,
    },
    /// Still complete but different: segments or ports changed.
    Changed {
        controller: BlockPos,
        formed: Formed,
    },
    /// Not complete. Sent when a structure breaks and again whenever the list of
    /// problems changes, so a screen can follow it.
    Broken {
        controller: BlockPos,
        report: Report,
    },
    /// The controller block is gone; the structure is no longer tracked.
    Removed { controller: BlockPos },
}

struct Tracked {
    blueprint: usize,
    last: Check,
}

/// Follows every controller and rechecks only the structures a block change or a
/// loaded chunk can reach. Nothing here polls; with no events it does no work, and
/// the cost of an event follows the controllers near it, not all of them.
#[derive(Default)]
pub struct Structures {
    blueprints: Vec<Blueprint>,
    /// The first blueprint each controller block belongs to.
    by_block: HashMap<BlockId, usize>,
    tracked: BTreeMap<BlockPos, Tracked>,
    index: ReachIndex,
    /// Chunks some structure reaches into that changed since its last check.
    deferred: BTreeSet<ChunkPos>,
    formed: usize,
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

    fn blueprint_for(&self, block: BlockId) -> Option<usize> {
        self.by_block.get(&block).copied()
    }

    fn send(&mut self, event: StructureEvent, out: &mut Vec<StructureEvent>) {
        self.changes += 1;
        out.push(event);
    }

    fn recheck(&mut self, world: &dyn BlockAccess, pos: BlockPos, out: &mut Vec<StructureEvent>) {
        let Some(t) = self.tracked.get_mut(&pos) else {
            return;
        };
        self.checks += 1;
        let now = check(&self.blueprints[t.blueprint], pos, world);
        if t.last == now {
            return;
        }
        let was = std::mem::replace(&mut t.last, now.clone());
        self.formed -= usize::from(matches!(was, Check::Formed(_)));
        self.formed += usize::from(matches!(now, Check::Formed(_)));
        let event = match (now, was) {
            (Check::Formed(formed), Check::Formed(_)) => StructureEvent::Changed {
                controller: pos,
                formed,
            },
            (Check::Formed(formed), _) => StructureEvent::Formed {
                controller: pos,
                formed,
            },
            (Check::Broken(report), _) => StructureEvent::Broken {
                controller: pos,
                report,
            },
        };
        self.send(event, out);
    }

    /// Start following the controller at `pos` if its block belongs to a
    /// blueprint. The first result is sent as an event. True if it is new.
    fn adopt(
        &mut self,
        world: &dyn BlockAccess,
        pos: BlockPos,
        out: &mut Vec<StructureEvent>,
    ) -> bool {
        let Some(blueprint) = world.block(pos).and_then(|b| self.blueprint_for(b)) else {
            return false;
        };
        if self.tracked.contains_key(&pos) {
            return false;
        }
        // A placeholder that differs from any real result, so the first check reports.
        let last = Check::Broken(Report {
            facing: crate::Facing::North,
            segments: u32::MAX,
            issues: vec![],
        });
        self.tracked.insert(pos, Tracked { blueprint, last });
        self.index.insert((pos, blueprint));
        self.recheck(world, pos, out);
        true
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
    /// [`Self::on_chunks_loaded`] and [`Self::defer_chunk`].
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
            if self.drop_replaced(pos, new, &mut out) {
                dirty.remove(&pos);
                fresh.remove(&pos);
            }
            dirty.extend(self.index.reaching(pos));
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
    /// call, once each. A structure whose controller is itself not loaded keeps
    /// its last result until its chunk returns.
    pub fn on_chunks_loaded(
        &mut self,
        world: &dyn BlockAccess,
        chunks: &[ChunkPos],
    ) -> Vec<StructureEvent> {
        if chunks.is_empty() {
            return Vec::new();
        }
        let mut stale: BTreeSet<BlockPos> = BTreeSet::new();
        for chunk in std::mem::take(&mut self.deferred).iter().chain(chunks) {
            stale.extend(self.index.touching(*chunk));
        }
        let mut out = Vec::new();
        for &chunk in chunks {
            out.extend(self.scan_chunk(world, chunk));
        }
        let mut dirty = Vec::new();
        for c in stale {
            let Some(block) = world.block(c) else {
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

    /// A chunk changed, went away or came in without a recheck being due yet.
    /// Results stay until [`Self::on_chunks_loaded`] runs or a block changes within
    /// [`Blueprint::reach`] of the controller; either then rechecks what reaches it.
    pub fn defer_chunk(&mut self, chunk: ChunkPos) {
        if self.index.touches(chunk) {
            self.deferred.insert(chunk);
        }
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
