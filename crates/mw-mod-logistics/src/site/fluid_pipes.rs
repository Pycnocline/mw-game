//! 世界里的流体管：把储罐和机器的流体口连成线，液体随工厂时钟流动。
//!
//! 和物品管（`pipes.rs`）同一套做法：记着世界里有哪些流体管格子，格子、端点、标签
//! 或箭头变了就重新扫描、换线，没变的线原样沿用。重建时管里的液体先退回源端，
//! 放不下的交还调用方，不会消失。端点是储罐方块和机器；机器取第一个输出罐当源、
//! 第一个输入罐当目标。

use super::conduits::Conduits;
use super::containers::Containers;
use super::track;
use super::transit::{self, Parked, Payload, Route};
use mw_logistics::arrow::WithArrows;
use mw_logistics::client::{FluidLink, Shared};
use mw_logistics::conduit::Family;
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, Ends};
use mw_logistics::store::Tank;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, World, WorldEvent};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

/// 线的一端接的是什么。储罐带上存储的身份，拆了重放的新储罐不会被当成旧的。
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Machine(usize),
    Tank(BlockPos, usize),
}

struct Run {
    chain: Chain,
    ends: (End, End),
    tanks: (Shared<Tank>, Shared<Tank>),
}

impl PartialEq for Run {
    fn eq(&self, other: &Self) -> bool {
        self.chain == other.chain && self.ends == other.ends
    }
}

/// 机器和储罐都是端点，储罐是容器：从储罐流向机器。
struct WorldEnds<'a> {
    factory: &'a Factory,
    tanks: &'a super::tanks::Tanks,
    world: &'a World,
}

impl Ends for WorldEnds<'_> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.tanks.is_tank(self.world, p)
    }
}

/// 在世界方块上维护端点和在途运输的线集。
pub struct FluidPipes {
    links: Shared<LinkSet>,
    runs: Vec<Run>,
    cells: BTreeSet<BlockPos>,
    dirty: bool,
    parked: Parked<mw_logistics::fluid::FluidLineState>,
}

impl FluidPipes {
    /// 把一个线集挂到工厂上，之后只在里面换线。
    pub fn new(factory: &mut Factory) -> Self {
        let links: Shared<LinkSet> = Arc::new(RwLock::new(LinkSet::default()));
        factory
            .plant
            .add_client(Box::new(SharedLinks(links.clone())));
        Self {
            links,
            runs: Vec::new(),
            cells: BTreeSet::new(),
            dirty: false,
            parked: Parked::new(),
        }
    }

    /// 世界事件：记下流体管格子，有变化就标记要重建。
    pub fn note(&mut self, world: &World, conduits: &Conduits, events: &[WorldEvent]) {
        let is_pipe = |id: BlockId| {
            conduits
                .blocks()
                .get(id)
                .is_some_and(|(f, _)| f == Family::FluidPipe)
        };
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    self.dirty |= track::track(&mut self.cells, pos, is_pipe(old), is_pipe(new));
                }
                WorldEvent::ChunkLoaded(c) => {
                    transit::scan_chunk(world, c, &mut self.cells, &is_pipe);
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }

    /// 标签、箭头或端点变了也要重建。
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// 有变化才重建，没变的线原样沿用。返回放不下的在途液体。
    pub fn rebuild(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.rebuild_with_tanks(world, conduits, factory, containers.tanks())
    }

    /// 同 [`Self::rebuild`]，直接借用储罐表而不依赖箱子存储。
    pub fn rebuild_with_tanks(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        tanks_store: &mut super::tanks::Tanks,
    ) -> Vec<Dropped> {
        if !std::mem::take(&mut self.dirty) {
            return Vec::new();
        }
        let mut chains: Vec<Chain> = Vec::new();
        let mut seen = BTreeSet::new();
        for &seed in &self.cells {
            if !seen.insert(seed) {
                continue;
            }
            let ends = WorldEnds {
                factory,
                tanks: tanks_store,
                world,
            };
            let Ok(chain) = scan(
                world,
                conduits.blocks(),
                conduits.tags(),
                &ends,
                &WithArrows(conduits.arrows()),
                seed,
            ) else {
                continue;
            };
            seen.extend(chain.cells.iter().copied());
            chains.push(chain);
        }
        let mut found: Vec<Run> = Vec::new();
        for chain in chains {
            let source = open_end(factory, tanks_store, world, chain.source, true);
            let target = open_end(factory, tanks_store, world, chain.target, false);
            if let (Some((a, ta)), Some((b, tb))) = (source, target) {
                found.push(Run {
                    chain,
                    ends: (a, b),
                    tanks: (ta, tb),
                });
            }
        }
        let (_, old_links) = self
            .links
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Vec::new(), Vec::new());
        let mut old: Vec<Option<(Run, FluidLink)>> = std::mem::take(&mut self.runs)
            .into_iter()
            .zip(old_links)
            .map(Some)
            .collect();
        let by_head = track::head_index(
            old.iter()
                .map(|o| o.as_ref().and_then(|(r, _)| r.chain.cells.first().copied())),
        );
        let (mut runs, mut links) = (Vec::new(), Vec::new());
        for run in found {
            let same = run
                .chain
                .cells
                .first()
                .and_then(|head| by_head.get(head))
                .and_then(|&i| {
                    if old[i].as_ref().is_some_and(|(r, _)| *r == run) {
                        old[i].take()
                    } else {
                        None
                    }
                });
            let link = match same {
                Some((_, link)) => link,
                None => {
                    let mut link = link_for(&run);
                    let mut state = self
                        .parked
                        .remove(&Route::of(&run.chain))
                        .unwrap_or_else(|| link.line.capture());
                    state.now_ms = factory.plant.now_ms().saturating_sub(state.pending_ms);
                    link.line.restore(state).expect("路径已匹配");
                    link
                }
            };
            runs.push(run);
            links.push(link);
        }
        let mut back = transit::release(&mut self.parked, world);
        for (run, mut link) in old.into_iter().flatten() {
            let Some((fluid, ml)) = link.line.drain() else {
                continue;
            };
            // 源储罐已经拆掉：它的存储没人认领了，液体不能退进去，要交给调用方。
            let alive = match run.ends.0 {
                End::Tank(pos, id) => tanks_store
                    .all()
                    .get(&pos)
                    .is_some_and(|t| Arc::as_ptr(t) as *const () as usize == id),
                End::Machine(_) => true,
            };
            let taken = if alive {
                link.src
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(fluid, ml)
                    .unwrap_or(0)
            } else {
                0
            };
            if taken < ml {
                back.push(Dropped {
                    pos: run.chain.source,
                    items: Vec::new(),
                    fluids: vec![(fluid, ml - taken)],
                });
            }
        }
        self.runs = runs;
        self.links
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Vec::new(), links);
        back
    }
}

mod fluid_transit;

/// 一端的身份和储罐句柄。机器取第一个输出罐当源、第一个输入罐当目标。
fn open_end(
    factory: &Factory,
    tanks: &mut super::tanks::Tanks,
    world: &World,
    pos: BlockPos,
    source: bool,
) -> Option<(End, Shared<Tank>)> {
    if let Some(id) = factory.machines.machine_at(pos) {
        return Some((End::Machine(id), factory.machine_tank(id, source, 0)?));
    }
    let tank = tanks.tank_at(world, pos)?;
    let identity = Arc::as_ptr(&tank) as *const () as usize;
    Some((End::Tank(pos, identity), tank))
}

fn link_for(run: &Run) -> FluidLink {
    let metal = |t: u8| Material {
        class: Class::Metal,
        tier: u32::from(t),
    };
    let segs: Vec<FluidSegment> = run
        .chain
        .tiers
        .iter()
        .map(|&t| {
            TierRules
                .fluid_segment(metal(t), Size::Standard)
                .unwrap_or(FluidSegment::tier(0))
        })
        .collect();
    let mut line = FluidLine::new(segs);
    line.rating = run
        .chain
        .tiers
        .iter()
        .map(|&t| TierRules.heat_rating(metal(t)))
        .min()
        .unwrap_or(line.rating);
    FluidLink {
        line,
        src: run.tanks.0.clone(),
        dst: run.tanks.1.clone(),
    }
}
