//! 世界里的物品管：把两台机器之间的直链建成线，货物随工厂时钟搬运。
//!
//! 扫描和方向规则在 `mw-logistics::net`，运行在 `mw-logistics::links`。本模块只做接线：
//! 记着世界里有哪些物品管格子，格子、端点或标签变了就重新扫描、换线。
//! 重建时在途货物先退回源机器，放不下的交还调用方，不会消失。

use super::conduits::Conduits;
use super::containers::Containers;
use mw_logistics::arrow::WithArrows;
use mw_logistics::belt::Line;
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::conduit::Family;
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, Ends};
use mw_logistics::store::ItemStore;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, World, WorldEvent, CHUNK_SIZE};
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
struct WorldEnds<'a> {
    factory: &'a Factory,
    containers: &'a Containers,
    world: &'a World,
}

impl Ends for WorldEnds<'_> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.containers.is_chest(self.world, p)
    }
}

/// 在世界方块上维护端点和在途运输的线集。
pub struct Pipes {
    links: Shared<LinkSet>,
    runs: Vec<Run>,
    cells: BTreeSet<BlockPos>,
    dirty: bool,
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
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if is_pipe(new) {
                        self.cells.insert(pos);
                    } else {
                        self.cells.remove(&pos);
                    }
                    self.dirty = true;
                }
                WorldEvent::ChunkLoaded(c) => {
                    self.scan_chunk(world, &is_pipe, c);
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }

    fn scan_chunk(&mut self, world: &World, is_pipe: &dyn Fn(BlockId) -> bool, c: ChunkPos) {
        let o = c.origin();
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let p = o.offset([x, y, z]);
                    if world.block(p).is_some_and(is_pipe) {
                        self.cells.insert(p);
                    }
                }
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
                containers,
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
            let source = self.open_end(factory, containers, world, chain.source, true);
            let target = self.open_end(factory, containers, world, chain.target, false);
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
        let (mut runs, mut items) = (Vec::new(), Vec::new());
        for run in found {
            let same = old
                .iter_mut()
                .find(|o| o.as_ref().is_some_and(|(r, _)| *r == run))
                .and_then(Option::take);
            let link = match same {
                Some((_, link)) => Some(link),
                None => self.link_for(&run),
            };
            if let Some(link) = link {
                runs.push(run);
                items.push(link);
            }
        }
        let mut back = Vec::new();
        for (run, mut link) in old.into_iter().flatten() {
            // 源箱子已经拆掉：它的存储没人认领了，货物不能退进去，要交给调用方。
            let alive = match run.ends.0 {
                End::Chest(pos, id) => containers
                    .chests()
                    .get(&pos)
                    .is_some_and(|c| Arc::as_ptr(c) as *const () as usize == id),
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
    fn open_end(
        &self,
        factory: &Factory,
        containers: &mut Containers,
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
        let chest = containers.chest_at(world, pos)?;
        let identity = Arc::as_ptr(&chest) as *const () as usize;
        let store: Shared<dyn ItemStore> = chest;
        Some((End::Chest(pos, identity), store))
    }

    fn link_for(&self, run: &Run) -> Option<ItemLink> {
        let segs = run
            .chain
            .tiers
            .iter()
            .map(|&t| {
                let m = Material {
                    class: Class::Metal,
                    tier: u32::from(t),
                };
                TierRules.item_segment(m, Size::Standard)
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

    /// 在途货物总数，测试和界面用。
    pub fn in_transit(&self) -> u32 {
        self.links
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .iter()
            .map(|l| l.line.in_transit())
            .sum()
    }

    /// 在跑的线数。
    pub fn run_count(&self) -> usize {
        self.runs.len()
    }
}
