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
use mw_logistics::conduit::{Family, Special};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, Ends, Skipped};
use mw_logistics::store::ItemStore;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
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

/// 在世界方块上维护端点和在途运输的线集。
pub struct Pipes {
    links: Shared<LinkSet>,
    runs: Vec<Run>,
    cells: BTreeSet<BlockPos>,
    dirty: bool,
    parked: Parked<mw_logistics::belt::LineState>,
    /// 源机器里值得取的物品编号。
    item_count: u32,
    /// 管格上设的入口白名单。
    filters: BTreeMap<BlockPos, Vec<u32>>,
    /// 分拣管各出口的名单，键是岔口格和出口序号。
    lists: BTreeMap<(BlockPos, u8), Vec<u32>>,
    /// 特殊管件的种类（过滤管、限量管、抽取管）。
    specials: BTreeMap<BlockPos, Special>,
    /// 限量管上设的每种物品上限。
    limits: BTreeMap<BlockPos, u32>,
    /// 驱动件（手摇柄、发条盒、小型动力机）的位置。
    parts: BTreeMap<BlockPos, mw_logistics::conduit::Part>,
    /// 抽取管源端泵的状态，线重建后接着用。
    drive_state: BTreeMap<BlockPos, drive::DriveState>,
    /// 带岔口的管网（分叉、分拣）。
    trees: trees::Trees,
    /// 传输节点的运行集，和它们的设置与进度。
    /// 小型动力机的电网口。
    motors: motor::Motors,
    nodes: Shared<node::NodeSet>,
    node_cfg: BTreeMap<BlockPos, node::NodeCfg>,
    /// 暂时没有运行集的节点（区块没载入、源箱缺失）管里的在途货。
    node_flights: BTreeMap<BlockPos, Vec<node_flight::Flight>>,
}

impl Pipes {
    /// 把一个线集挂到工厂上，之后只在里面换线。`item_count` 是物品表的大小。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let links: Shared<LinkSet> = Arc::new(RwLock::new(LinkSet::default()));
        factory
            .plant
            .add_client(Box::new(SharedLinks(links.clone())));
        let tree_set: Shared<mw_logistics::tree_set::TreeSet> = Arc::default();
        let motors = motor::Motors::attach(factory, &links, &tree_set);
        let nodes: Shared<node::NodeSet> = Arc::new(RwLock::new(node::NodeSet::default()));
        factory
            .plant
            .add_client(Box::new(node::SharedNodes(nodes.clone())));
        Self {
            links,
            runs: Vec::new(),
            cells: BTreeSet::new(),
            dirty: false,
            parked: Parked::new(),
            item_count: item_count as u32,
            filters: BTreeMap::new(),
            lists: BTreeMap::new(),
            specials: BTreeMap::new(),
            limits: BTreeMap::new(),
            parts: BTreeMap::new(),
            drive_state: BTreeMap::new(),
            motors,
            trees: trees::Trees::new(factory, tree_set),
            nodes,
            node_cfg: BTreeMap::new(),
            node_flights: BTreeMap::new(),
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
        self.note_specials(world, conduits, events);
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if !is_pipe(new) {
                        self.forget_filter(pos);
                        self.forget_lists(pos);
                    }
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
        let covered = self.node_covered(world, conduits, factory, chests);
        let mut chains: Vec<Chain> = Vec::new();
        let mut branches = Vec::new();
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
            let chain = match scan(
                world,
                conduits.blocks(),
                conduits.tags(),
                &ends,
                &WithArrows(conduits.arrows()),
                seed,
            ) {
                Ok(chain) => chain,
                Err(Skipped::Branch(_)) => {
                    branches.push(seed);
                    continue;
                }
                Err(_) => continue,
            };
            seen.extend(chain.cells.iter().copied());
            if chain.cells.iter().any(|c| covered.contains(c)) {
                continue;
            }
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
        self.keep_drives(&old);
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
                    if old[i]
                        .as_ref()
                        .is_some_and(|(r, l)| *r == run && self.pump_fits(&run, l))
                    {
                        old[i].take()
                    } else {
                        None
                    }
                });
            let link = match same {
                Some((_, link)) => Some(link),
                None => {
                    let mut link = self.link_for(&run, factory);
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
            give_back(chests, &run, &mut link, &mut back);
        }
        self.runs = runs;
        self.links
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(items, Vec::new());
        self.record_motor_slots(factory);
        self.apply_filters();
        back.extend(self.rebuild_trees(&branches, world, conduits, factory, chests));
        back.extend(self.rebuild_nodes(world, conduits, factory, chests));
        back
    }
}

mod cargo_view;
mod drive;
mod ends;
mod filter;
mod item_transit;
mod link;
mod lists;
mod motor;
mod node;
mod node_flight;
mod node_net;
mod node_run;
mod node_save;
mod special;
mod tree_settings;
mod trees;
mod trees_codec;
pub use cargo_view::CargoPlace;
use ends::{give_back, WorldEnds};
pub use filter::FilterError;
pub use lists::{MAX_EXITS, MAX_ITEMS};
pub use node_flight::NodeCargo;
