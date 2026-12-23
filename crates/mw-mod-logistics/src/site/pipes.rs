//! 世界里的物品管：把两台机器之间的直链建成线，货物随工厂时钟搬运。
//!
//! 扫描和方向规则在 `mw-logistics::net`，运行在 `mw-logistics::links`。本模块只做接线：
//! 记着世界里有哪些物品管格子，格子、端点或标签变了就重新扫描受影响的管网、换线（`rebuild.rs`）。
//! 重建时在途货物先退回源机器，放不下的交还调用方，不会消失。

use super::conduits::Conduits;
use super::containers::{ChestAccess, Containers};
use super::nets::{Nets, Rescan, Scope};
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
    /// 所在分组的身份，线按它升序排。
    head: BlockPos,
    /// 这次重建碰过，设置要重新落一遍。
    fresh: bool,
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
    nets: Nets,
    /// 有事件要求重建。
    dirty: bool,
    /// 重建时要重扫的范围。区块卸载不记范围、不触发重建，保留现有管线继续运货。
    scope: Scope,
    parked: Parked<mw_logistics::belt::LineState>,
    /// 搬家时断开的线里的货，下次重建时交还。
    cut: Vec<Dropped>,
    /// 正在搬家的岔口，出口序号怎么变。
    exit_moves: BTreeMap<(BlockPos, u8), u8>,
    /// 源机器里值得取的物品编号。
    item_count: u32,
    /// 管格上设的入口白名单。
    filters: BTreeMap<BlockPos, Vec<u32>>,
    /// 分拣管各出口的名单，键是岔口格和出口序号。
    lists: BTreeMap<(BlockPos, u8), Vec<u32>>,
    /// 规则卡片的原文，键是格子和名单位置（出口序号，或 [`ENTRY_SLOT`]）。
    rules: BTreeMap<(BlockPos, u8), String>,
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
    /// 小型动力机的电网口。
    motors: motor::Motors,
    /// 传输节点的运行集，和它们的设置与进度。
    nodes: Shared<node::NodeSet>,
    /// 调度网：调度节点的设置、连通关系和在途货。
    routes: Shared<route::RouteSet>,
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
        let routes: Shared<route::RouteSet> = Arc::default();
        factory
            .plant
            .add_client(Box::new(route::SharedRoutes(routes.clone())));
        Self {
            links,
            runs: Vec::new(),
            cells: BTreeSet::new(),
            nets: Nets::default(),
            dirty: false,
            scope: Scope::default(),
            parked: Parked::new(),
            cut: Vec::new(),
            exit_moves: BTreeMap::new(),
            item_count: item_count as u32,
            filters: BTreeMap::new(),
            lists: BTreeMap::new(),
            rules: BTreeMap::new(),
            specials: BTreeMap::new(),
            limits: BTreeMap::new(),
            parts: BTreeMap::new(),
            drive_state: BTreeMap::new(),
            motors,
            trees: trees::Trees::new(factory, tree_set),
            nodes,
            routes,
            node_cfg: BTreeMap::new(),
            node_flights: BTreeMap::new(),
        }
    }
}

mod cargo_view;
mod drive;
mod ends;
mod events;
mod filter;
mod haul;
mod item_transit;
mod link;
mod lists;
mod motor;
mod node;
mod node_flight;
mod node_net;
mod node_run;
mod node_save;
mod rebuild;
mod route;
mod route_api;
mod route_codec;
mod route_ledger;
mod route_net;
mod route_push;
mod route_run;
mod route_save;
mod rules;
mod special;
mod tree_settings;
mod trees;
mod trees_codec;
pub use cargo_view::CargoPlace;
use ends::{give_back, WorldEnds};
pub use filter::FilterError;
pub use lists::{MAX_EXITS, MAX_ITEMS};
pub use node_flight::NodeCargo;
pub use route::{RouteError, RouteReport, MAX_ORDERS, ROUTE_INTERVAL_MS};
pub use rules::ENTRY_SLOT;
