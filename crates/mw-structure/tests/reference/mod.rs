//! 改动前的跟踪器：每条事件扫遍全部控制器，每个区块加载重检全部已加载的控制器。
//! 只作对照，不要优化；规则变了要连同这里一起独立改写。
mod check;

pub use check::check;
use mw_structure::{Blueprint, Cell, Check, Facing, Report, StructureEvent};
use mw_world::{coord, BlockAccess, BlockPos, ChunkPos, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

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

    /// The last result for the structure with this controller.
    pub fn state(&self, controller: BlockPos) -> Option<&Check> {
        self.tracked.get(&controller).map(|t| &t.last)
    }

    /// Controllers being followed, in position order.
    pub fn controllers(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.tracked.keys().copied()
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
            facing: Facing::North,
            segments: u32::MAX,
            total: 0,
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
                let r = reach(&self.blueprints[t.blueprint]);
                if (pos.x - c.x).abs() <= coord(r)
                    && (pos.y - c.y).abs() <= coord(r)
                    && (pos.z - c.z).abs() <= coord(r)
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
                        chunk.x * coord(CHUNK_SIZE) + coord(dx),
                        chunk.y * coord(CHUNK_SIZE) + coord(dy),
                        chunk.z * coord(CHUNK_SIZE) + coord(dz),
                    );
                    self.adopt(world, pos, &mut out);
                }
            }
        }
        out
    }

    /// 改动前 `StructureSite::apply` 处理区块加载的做法：先扫描新区块，再把全部已加载的控制器重报一遍。
    /// 原来重报排在本批编辑之后；这里单独成一步，只有不含编辑的批次才能比事件先后，混合批次比最终状态。
    pub fn load_chunks(
        &mut self,
        world: &dyn BlockAccess,
        chunks: &[ChunkPos],
    ) -> Vec<StructureEvent> {
        let mut out = Vec::new();
        let mut reload = Vec::new();
        for &chunk in chunks {
            for pos in self.controllers() {
                if let Some(id) = world.block(pos) {
                    reload.push(WorldEvent::BlockChanged {
                        pos,
                        old: id,
                        new: id,
                    });
                }
            }
            out.extend(self.scan_chunk(world, chunk));
        }
        out.extend(self.on_events(world, &reload));
        out
    }
}

/// 改动前的检查半径：任一轴上离控制器最远的距离，四面八方取同一个数。
fn reach(bp: &Blueprint) -> i32 {
    let max_n = bp.telescope.as_ref().map_or(0, |t| t.max as i32);
    let mut r = 0;
    let mut see = |c: &Cell, shift: [i32; 3], n: i32| {
        for (a, &at) in c.at.iter().enumerate() {
            r = r.max((at + shift[a] * n).abs());
        }
    };
    bp.cells.iter().for_each(|c| see(c, [0; 3], 0));
    if let Some(t) = &bp.telescope {
        for n in 0..=max_n {
            t.cells.iter().for_each(|c| see(c, t.step, n));
            t.tail.iter().for_each(|c| see(c, t.step, n));
        }
    }
    r
}
