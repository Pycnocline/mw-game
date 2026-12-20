//! 世界里的物品管：把两台机器之间的直链建成线，货物随工厂时钟搬运。
//!
//! 扫描和方向规则在 `mw-logistics::net`，运行在 `mw-logistics::links`。本模块只做接线：
//! 记着世界里有哪些物品管格子，格子、端点或标签变了就重新扫描、换线。
//! 重建时在途货物先退回源机器，放不下的交还调用方，不会消失。

use super::conduits::Conduits;
use super::containers::{ChestAccess, Containers};
use super::track;
use super::transit::{self, Parked, Payload, Route};
use mw_logistics::arrow::WithArrows;
use mw_logistics::belt::Line;
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::conduit::Family;
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, Ends};
use mw_logistics::store::ItemStore;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, World, WorldEvent};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

/// 线的一端接的是什么。箱子带上存储的身份，拆了重放的新箱子不会被当成旧的。
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Machine(usize),
    Chest(BlockPos, usize),
}

/// 一条在跑的线和它接的两端，加上两端的存储句柄。比较只看链和两端的身份。
struct Run {
    chain: Chain,
    ends: (End, End),
    faces: (Shared<dyn ItemStore>, Shared<dyn ItemStore>),
}

impl PartialEq for Run {
    fn eq(&self, other: &Self) -> bool {
        self.chain == other.chain && self.ends == other.ends
    }
}

/// 机器和箱子都是端点，箱子是容器：从箱子流向机器。
struct WorldEnds<'a, C> {
    factory: &'a Factory,
    chests: &'a C,
    world: &'a World,
}

impl<C: ChestAccess> Ends for WorldEnds<'_, C> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.chests.is_chest_block(self.world, p)
    }
}

/// 在世界方块上维护端点和在途运输的线集。
pub struct Pipes {
    links: Shared<LinkSet>,
    runs: Vec<Run>,
    cells: BTreeSet<BlockPos>,
    dirty: bool,
    parked: Parked<mw_logistics::belt::LineState>,
    /// 源机器里值得取的物品编号。
    all_items: Vec<u32>,
}

impl Pipes {
    /// 把一个线集挂到工厂上，之后只在里面换线。`item_count` 是物品表的大小。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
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
            all_items: (0..item_count as u32).collect(),
        }
    }

    /// 世界事件：记下物品管格子，有变化就标记要重建。
    pub fn note(&mut self, world: &World, conduits: &Conduits, events: &[WorldEvent]) {
        let is_pipe = |id: BlockId| {
            conduits
                .blocks()
                .get(id)
                .is_some_and(|(f, _)| f == Family::ItemPipe)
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

    /// 标签变了也要重建。
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// 有变化才重建，没变的线原样沿用，货物不动。返回放不下的在途货物。
    pub fn rebuild(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.rebuild_with_chests(world, conduits, factory, containers)
    }

    /// 同 [`Self::rebuild`]，允许宿主注入底座箱子存储。
    pub fn rebuild_with_chests<C: ChestAccess>(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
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
                chests,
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
            let source = self.open_end(factory, chests, world, chain.source, true);
            let target = self.open_end(factory, chests, world, chain.target, false);
            if let (Some((a, fa)), Some((b, fb))) = (source, target) {
                found.push(Run {
                    chain,
                    ends: (a, b),
                    faces: (fa, fb),
                });
            }
        }
        let (old_links, _) = self
            .links
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Vec::new(), Vec::new());
        let mut old: Vec<Option<(Run, ItemLink)>> = std::mem::take(&mut self.runs)
            .into_iter()
            .zip(old_links)
            .map(Some)
            .collect();
        let by_head = track::head_index(
            old.iter()
                .map(|o| o.as_ref().and_then(|(r, _)| r.chain.cells.first().copied())),
        );
        let (mut runs, mut items) = (Vec::new(), Vec::new());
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
                Some((_, link)) => Some(link),
                None => {
                    let mut link = self.link_for(&run);
                    if let Some(link) = &mut link {
                        let mut state = self
                            .parked
                            .remove(&Route::of(&run.chain))
                            .unwrap_or_else(|| link.line.capture());
                        state.now_ms = factory.plant.now_ms();
                        link.line.restore(state).expect("路径已匹配");
                    }
                    link
                }
            };
            if let Some(link) = link {
                runs.push(run);
                items.push(link);
            }
        }
        let mut back = transit::release(&mut self.parked, world);
        for (run, mut link) in old.into_iter().flatten() {
            // 源箱子已经拆掉：它的存储没人认领了，货物不能退进去，要交给调用方。
            let alive = match run.ends.0 {
                End::Chest(pos, id) => chests.chest_identity(pos) == Some(id),
                End::Machine(_) => true,
            };
            for stack in link.line.drain() {
                let taken = if alive {
                    link.src
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .give(stack)
                } else {
                    0
                };
                if taken < stack.count {
                    back.push(Dropped {
                        pos: run.chain.source,
                        items: vec![(stack.item, stack.count - taken)],
                        fluids: Vec::new(),
                    });
                }
            }
        }
        self.runs = runs;
        self.links
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(items, Vec::new());
        back
    }

    /// 一端的身份和存储句柄。`source` 为真时机器取货按物品表，否则只收货。
    fn open_end<C: ChestAccess>(
        &self,
        factory: &Factory,
        chests: &mut C,
        world: &World,
        pos: BlockPos,
        source: bool,
    ) -> Option<(End, Shared<dyn ItemStore>)> {
        if let Some(id) = factory.machines.machine_at(pos) {
            let outputs = if source {
                self.all_items.clone()
            } else {
                Vec::new()
            };
            return Some((End::Machine(id), factory.machine_face(id, outputs)?));
        }
        let (identity, store) = chests.chest_endpoint(world, pos)?;
        Some((End::Chest(pos, identity), store))
    }

    fn link_for(&self, run: &Run) -> Option<ItemLink> {
        let segs = run
            .chain
            .tiers
            .iter()
            .zip(&run.chain.wide)
            .map(|(&t, &wide)| {
                let m = Material {
                    class: Class::Metal,
                    tier: u32::from(t),
                };
                TierRules.item_segment(m, if wide { Size::Wide } else { Size::Standard })
            })
            .collect();
        Some(ItemLink {
            line: Line::new(segs),
            pump: None,
            motor: None,
            src: run.faces.0.clone(),
            dst: run.faces.1.clone(),
        })
    }
}

mod item_transit;
