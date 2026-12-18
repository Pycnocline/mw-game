//! 世界里的物品管：把两台机器之间的直链建成线，货物随工厂时钟搬运。
//!
//! 扫描和方向规则在 `mw-logistics::net`，运行在 `mw-logistics::links`。本模块只做接线：
//! 记着世界里有哪些物品管格子，格子、端点或标签变了就重新扫描、换线。
//! 重建时在途货物先退回源机器，放不下的交还调用方，不会消失。

use crate::conduits::Conduits;
use mw_logistics::belt::Line;
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::conduit::Family;
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, ContainerFirst, Ends};
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, World, WorldEvent, CHUNK_SIZE};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

/// 一条在跑的线和它接的两台机器。机器换了编号，线就要重建。
#[derive(PartialEq, Eq)]
struct Run {
    chain: Chain,
    ids: (usize, usize),
}

/// 工厂里的机器就是端点；第一版没有容器。
struct MachineEnds<'a>(&'a Factory);

impl Ends for MachineEnds<'_> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.0.machines.machine_at(p).is_some()
    }
}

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
        let links: Shared<LinkSet> = Rc::new(RefCell::new(LinkSet::default()));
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
    ) -> Vec<Dropped> {
        if !std::mem::take(&mut self.dirty) {
            return Vec::new();
        }
        let ends = MachineEnds(factory);
        let mut found: Vec<Run> = Vec::new();
        let mut seen = BTreeSet::new();
        for &seed in &self.cells {
            if !seen.insert(seed) {
                continue;
            }
            let Ok(chain) = scan(
                world,
                conduits.blocks(),
                conduits.tags(),
                &ends,
                &ContainerFirst,
                seed,
            ) else {
                continue;
            };
            seen.extend(chain.cells.iter().copied());
            let id = |p| factory.machines.machine_at(p);
            if let (Some(a), Some(b)) = (id(chain.source), id(chain.target)) {
                found.push(Run { chain, ids: (a, b) });
            }
        }
        let (old_links, _) = self.links.borrow_mut().replace(Vec::new(), Vec::new());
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
                None => self.link_for(factory, &run),
            };
            if let Some(link) = link {
                runs.push(run);
                items.push(link);
            }
        }
        let mut back = Vec::new();
        for (run, mut link) in old.into_iter().flatten() {
            for stack in link.line.drain() {
                let taken = link.src.borrow_mut().give(stack);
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
        self.links.borrow_mut().replace(items, Vec::new());
        back
    }

    fn link_for(&self, factory: &Factory, run: &Run) -> Option<ItemLink> {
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
            src: factory.machine_face(run.ids.0, self.all_items.clone())?,
            dst: factory.machine_face(run.ids.1, Vec::new())?,
        })
    }

    /// 在途货物总数，测试和界面用。
    pub fn in_transit(&self) -> u32 {
        self.links
            .borrow()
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
