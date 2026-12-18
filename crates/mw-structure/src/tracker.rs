use crate::blueprint::Blueprint;
use crate::check::{check, Check, Formed, Report};
use mw_world::{BlockAccess, BlockPos, ChunkPos, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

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

/// Follows every controller and rechecks only the structures a block change can
/// reach. Nothing here polls; with no events it does no work.
#[derive(Default)]
pub struct Structures {
    blueprints: Vec<Blueprint>,
    tracked: BTreeMap<BlockPos, Tracked>,
    checks: u64,
}

impl Structures {
    pub fn add_blueprint(&mut self, bp: Blueprint) -> usize {
        self.blueprints.push(bp);
        self.blueprints.len() - 1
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

    /// How many full checks have run, for tests and tuning.
    pub fn checks_run(&self) -> u64 {
        self.checks
    }

    fn blueprint_for(&self, block: mw_world::BlockId) -> Option<usize> {
        self.blueprints
            .iter()
            .position(|b| b.controllers.contains(&block))
    }

    fn recheck(&mut self, world: &dyn BlockAccess, pos: BlockPos, out: &mut Vec<StructureEvent>) {
        let Some(t) = self.tracked.get(&pos) else {
            return;
        };
        self.checks += 1;
        let now = check(&self.blueprints[t.blueprint], pos, world);
        let was = &t.last;
        if *was != now {
            out.push(match (&now, was) {
                (Check::Formed(f), Check::Formed(_)) => StructureEvent::Changed {
                    controller: pos,
                    formed: f.clone(),
                },
                (Check::Formed(f), _) => StructureEvent::Formed {
                    controller: pos,
                    formed: f.clone(),
                },
                (Check::Broken(r), _) => StructureEvent::Broken {
                    controller: pos,
                    report: r.clone(),
                },
            });
        }
        if let Some(t) = self.tracked.get_mut(&pos) {
            t.last = now;
        }
    }

    /// Start following the controller at `pos` if its block belongs to a
    /// blueprint. The first result is sent as an event.
    fn adopt(&mut self, world: &dyn BlockAccess, pos: BlockPos, out: &mut Vec<StructureEvent>) {
        let Some(block) = world.block(pos) else {
            return;
        };
        let Some(bp) = self.blueprint_for(block) else {
            return;
        };
        if self.tracked.contains_key(&pos) {
            return;
        }
        // A placeholder that differs from any real result, so the first check reports.
        let placeholder = Check::Broken(Report {
            facing: crate::Facing::North,
            segments: u32::MAX,
            issues: vec![],
        });
        self.tracked.insert(
            pos,
            Tracked {
                blueprint: bp,
                last: placeholder,
            },
        );
        self.recheck(world, pos, out);
    }

    /// Apply world events. Each affected structure is checked once, however many
    /// of its blocks changed.
    pub fn on_events(
        &mut self,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        let mut dirty: BTreeSet<BlockPos> = BTreeSet::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            let same = self
                .tracked
                .get(&pos)
                .is_some_and(|t| self.blueprint_for(new) == Some(t.blueprint));
            if self.tracked.contains_key(&pos) && !same {
                self.tracked.remove(&pos);
                dirty.remove(&pos);
                out.push(StructureEvent::Removed { controller: pos });
            }
            for (&c, t) in &self.tracked {
                let r = self.blueprints[t.blueprint].reach();
                if (pos.x - c.x).abs() <= r && (pos.y - c.y).abs() <= r && (pos.z - c.z).abs() <= r
                {
                    dirty.insert(c);
                }
            }
            self.adopt(world, pos, &mut out);
        }
        for c in dirty {
            self.recheck(world, c, &mut out);
        }
        out
    }

    /// Look through a loaded chunk for controllers not yet followed.
    pub fn scan_chunk(&mut self, world: &dyn BlockAccess, chunk: ChunkPos) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        for dx in 0..CHUNK_SIZE {
            for dy in 0..CHUNK_SIZE {
                for dz in 0..CHUNK_SIZE {
                    let pos = BlockPos::new(
                        chunk.x * CHUNK_SIZE + dx,
                        chunk.y * CHUNK_SIZE + dy,
                        chunk.z * CHUNK_SIZE + dz,
                    );
                    self.adopt(world, pos, &mut out);
                }
            }
        }
        out
    }
}
