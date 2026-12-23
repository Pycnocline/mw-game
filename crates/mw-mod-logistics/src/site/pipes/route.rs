//! 调度网：调度节点贴在容器旁，节点之间靠管连通，按模块互相调货。
//!
//! 规则（选供货点、预留、维持、扩位件、清扫、兜底）在 `mw-pathfind`，这里只做接线：
//! 把世界里的节点和管搜成连通关系（`route_net`），每个规划周期按规则调货（`route_run`），
//! 货像传输节点的货一样在管里走、到点才进目的地。货只由源节点的容器取出，
//! 到站放不下的退回源容器，所以任何时刻每件货只属于容器或某一包在途货。
//! 全部整数、只看游戏时间，怎么切分推进结果都一样。

use super::node_flight::Flight;
use super::*;
use mw_pathfind::logistics_routed_pipes_later::{Failure, NodeError, Sweeper, WideNode};
use mw_power::{LoadReq, Power as Watts, PowerClient};

/// 调度网每隔多久规划一次，毫秒。
pub const ROUTE_INTERVAL_MS: u64 = 1_000;
/// 满仓的节点这么久内不再被当作收货点，毫秒。
pub(super) const FULL_BACKOFF_MS: u64 = 10_000;
/// 一个节点最多同时挂着几条下单。
pub const MAX_ORDERS: usize = 8;

/// 设置调度节点时被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    /// 这一格不是调度节点。
    NotARoute,
    /// 模块位已满、扩位件已满或抽出档位不对。
    Node(NodeError),
    /// 下单需要节点上装了请求台模块。
    NoDesk,
    /// 序号超出现有模块数。
    BadIndex,
    /// 物品编号不在物品表里，或件数为 0，或下单已满。
    BadOrder,
}

/// 一个节点的可存设置：模块和还没送完的下单（物品、剩余件数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RouteCfg {
    pub node: WideNode,
    pub orders: Vec<(u32, u32)>,
}

impl Default for RouteCfg {
    fn default() -> Self {
        Self {
            node: WideNode::new(0),
            orders: Vec::new(),
        }
    }
}

/// 从一个节点出发能到的另一个节点，和这条路上的限制。
pub(super) struct Link {
    pub to: BlockPos,
    /// 路上每份白名单；物品必须在所有名单里。
    pub allow: Vec<Vec<u32>>,
    /// 货走过的管格，带档位。
    pub path: Vec<(BlockPos, u8)>,
}

impl Link {
    pub(super) fn allows(&self, item: u32) -> bool {
        self.allow.iter().all(|l| l.contains(&item))
    }
}

/// 一个在跑的调度节点。
pub(super) struct RouteRun {
    pub pos: BlockPos,
    /// 节点面向的容器。
    pub store: Shared<dyn ItemStore>,
    pub links: Vec<Link>,
    /// 这个节点发出、还在管里的货。
    pub flights: Vec<Flight>,
    /// 满仓后到这个时间前不当收货点，不存档。
    pub full_until: u64,
    pub sweeper: Sweeper,
}

/// 所有调度节点，作为一个工厂时钟客户端。
#[derive(Default)]
pub struct RouteSet {
    pub(super) runs: Vec<RouteRun>,
    pub(super) cfgs: BTreeMap<BlockPos, RouteCfg>,
    /// 暂时没有运行节点（区块没载入）的在途货。
    pub(super) parked: BTreeMap<BlockPos, Vec<Flight>>,
    /// 下一次规划的时间；0 表示还没排过。
    pub(super) next_ms: u64,
    /// 节点拆掉后交还调用方的货，下次重建返回。
    pub(super) released: Vec<mw_machine::Dropped>,
    pub(super) book: super::route_ledger::Book,
    /// 最近一次规划或落地的时间，账本按它算十分钟窗口。
    pub(super) last_ms: u64,
}

impl PowerClient for RouteSet {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let plan = (!self.runs.is_empty() && self.next_ms != 0).then_some(self.next_ms);
        plan.into_iter()
            .chain(
                self.runs
                    .iter()
                    .flat_map(|r| r.flights.iter().map(|f| f.arrive_ms)),
            )
            .filter(|&t| t > now_ms)
            .min()
    }

    fn deliver(&mut self, _: u64) {}

    fn step(&mut self, now_ms: u64, _: &[Watts]) {
        loop {
            let arrival = self
                .runs
                .iter()
                .enumerate()
                .flat_map(|(s, r)| r.flights.iter().enumerate().map(move |(i, f)| (s, i, f)))
                .filter(|(_, _, f)| f.arrive_ms <= now_ms)
                .min_by_key(|(s, i, f)| (f.arrive_ms, *s, *i))
                .map(|(s, i, f)| (s, i, f.arrive_ms));
            let plan = (!self.runs.is_empty() && self.next_ms != 0 && self.next_ms <= now_ms)
                .then_some(self.next_ms);
            match (arrival, plan) {
                (Some((s, i, at)), p) if p.is_none_or(|t| at <= t) => self.land(s, i, at),
                (_, Some(t)) => {
                    self.next_ms += ROUTE_INTERVAL_MS;
                    self.plan(t);
                }
                _ => break,
            }
        }
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

/// 工厂时钟持有的句柄；重建只换里面的内容。
pub(super) struct SharedRoutes(pub(super) Shared<RouteSet>);

impl PowerClient for SharedRoutes {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_event_ms(now_ms)
    }

    fn deliver(&mut self, now_ms: u64) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .deliver(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(now_ms, granted);
    }

    fn supports_parallel_window(&self) -> bool {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .supports_parallel_window()
    }
}

/// 节点现状，给探测工具和窗口读。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteReport {
    /// 能到的其他节点数。
    pub reachable: usize,
    /// 这个节点发出、还在管里的件数。
    pub in_flight: u32,
    /// 还没送完的下单（物品编号，剩余件数）。
    pub orders: Vec<(u32, u32)>,
    /// 近十分钟这个节点发出的件数。
    pub sent: u32,
    /// 近十分钟这个节点收到的件数。
    pub received: u32,
    /// 全网近十分钟没送成的原因，次数多的在前。
    pub failures: Vec<(Failure, u32)>,
}
