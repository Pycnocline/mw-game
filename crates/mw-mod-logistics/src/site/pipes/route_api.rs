//! 调度网对外的设置与查询：装拆模块、扩位件、下单、读节点现状。

use super::route::{RouteCfg, RouteReport};
use super::*;
use mw_logistics::conduit::Part;
use mw_pathfind::logistics_routed_pipes_later::{Plug, WideNode, BASE_SLOTS};

impl Pipes {
    /// 这一格是不是调度节点。
    pub fn is_route(&self, cell: BlockPos) -> bool {
        self.parts.get(&cell).is_some_and(|p| p.is_route())
    }

    /// 调度节点上的模块，按插入顺序。
    pub fn route_plugs(&self, cell: BlockPos) -> Vec<Plug> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        set.cfgs
            .get(&cell)
            .map_or_else(Vec::new, |c| c.node.plugs().to_vec())
    }

    /// 调度节点装了几个扩位件。
    pub fn route_kits(&self, cell: BlockPos) -> usize {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        set.cfgs
            .get(&cell)
            .map_or(0, |c| c.node.slots() - BASE_SLOTS)
    }

    fn with_route<T>(
        &mut self,
        cell: BlockPos,
        f: impl FnOnce(&mut RouteCfg, &dyn Fn(u32) -> bool) -> Result<T, RouteError>,
    ) -> Result<T, RouteError> {
        if !self.is_route(cell) {
            return Err(RouteError::NotARoute);
        }
        let count = self.item_count;
        let known = move |i: u32| i < count;
        let mut set = self.routes.write().unwrap_or_else(|e| e.into_inner());
        f(set.cfgs.entry(cell).or_default(), &known)
    }

    /// 装一个模块。
    pub fn route_add(&mut self, cell: BlockPos, plug: Plug) -> Result<(), RouteError> {
        self.with_route(cell, |c, _| c.node.insert(plug).map_err(RouteError::Node))
    }

    /// 拆掉第 `index` 个模块；其余模块顺序不变。
    pub fn route_remove(&mut self, cell: BlockPos, index: usize) -> Result<(), RouteError> {
        self.with_route(cell, |c, _| {
            let mut plugs = c.node.plugs().to_vec();
            if index >= plugs.len() {
                return Err(RouteError::BadIndex);
            }
            plugs.remove(index);
            c.node = rebuilt(c.node.slots(), plugs)?;
            Ok(())
        })
    }

    /// 把扩位件数设成 `kits`（0 到 2）；模块多于新位数时拒绝。
    pub fn route_set_kits(&mut self, cell: BlockPos, kits: usize) -> Result<(), RouteError> {
        self.with_route(cell, |c, _| {
            let slots = BASE_SLOTS + kits;
            c.node = rebuilt(slots, c.node.plugs().to_vec())?;
            Ok(())
        })
    }

    /// 在空节点上或已试装的节点上调整扩位件，失败时不改原节点。
    pub fn route_with_kits(node: &WideNode, kits: u8) -> Result<WideNode, RouteError> {
        rebuilt(BASE_SLOTS + usize::from(kits), node.plugs().to_vec())
    }

    /// 整盘载入：用已试装完的配置一次替换模块与扩位件，和清空操作一样移除旧下单。
    pub fn route_replace(&mut self, cell: BlockPos, node: WideNode) -> Result<(), RouteError> {
        self.with_route(cell, |c, _| {
            *c = RouteCfg {
                node,
                orders: Vec::new(),
            };
            Ok(())
        })
    }

    /// 清空模块、扩位件和下单。
    pub fn route_clear(&mut self, cell: BlockPos) -> Result<(), RouteError> {
        self.with_route(cell, |c, _| {
            *c = RouteCfg::default();
            Ok(())
        })
    }

    /// 请求器能绑定的节点，包括内置请求台的请求桌。只查目标格的配置。
    pub fn accepts_orders(&self, cell: BlockPos) -> bool {
        use mw_pathfind::logistics_routed_pipes::Module;
        self.is_route_desk(cell)
            || (self.is_route(cell)
                && self
                    .routes
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .cfgs
                    .get(&cell)
                    .is_some_and(|c| c.node.plugs().contains(&Plug::Core(Module::Desk))))
    }

    /// 订单上限按物品种类计。已满时仍可追加现有物品的数量。
    pub fn route_order_fits(&self, cell: BlockPos, item: u32, count: u32) -> bool {
        count > 0
            && item < self.item_count
            && self.accepts_orders(cell)
            && self
                .routes
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .cfgs
                .get(&cell)
                .is_none_or(|c| c.orders.len() < MAX_ORDERS || c.orders.iter().any(|o| o.0 == item))
    }

    /// 向网络下单：要这个节点的容器收到 `count` 件 `item`。节点上要有请求台模块。
    pub fn route_order(&mut self, cell: BlockPos, item: u32, count: u32) -> Result<(), RouteError> {
        use mw_pathfind::logistics_routed_pipes::Module;
        let is_desk = self.parts.get(&cell) == Some(&Part::RouteDesk);
        self.with_route(cell, |c, known| {
            if count == 0 || !known(item) {
                return Err(RouteError::BadOrder);
            }
            if !is_desk && !c.node.plugs().contains(&Plug::Core(Module::Desk)) {
                return Err(RouteError::NoDesk);
            }
            if let Some(o) = c.orders.iter_mut().find(|o| o.0 == item) {
                o.1 = o.1.saturating_add(count);
            } else if c.orders.len() >= MAX_ORDERS {
                return Err(RouteError::BadOrder);
            } else {
                c.orders.push((item, count));
            }
            Ok(())
        })
    }

    /// 查询单个节点的待交付清单。窗口不必为此遍历运行节点或统计全网账本。
    pub fn route_orders(&self, cell: BlockPos) -> Vec<(u32, u32)> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        set.cfgs
            .get(&cell)
            .map_or_else(Vec::new, |c| c.orders.clone())
    }

    /// 一个节点现在的连通和在途情况；不是调度节点或还没运行为 `None`。
    pub fn route_report(&self, cell: BlockPos) -> Option<RouteReport> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        let run = set.runs.iter().find(|r| r.pos == cell)?;
        let stats = set.stats_of(cell);
        Some(RouteReport {
            sent: stats.sent,
            received: stats.received,
            failures: set.failures(),
            reachable: run.links.len(),
            in_flight: run.flights.iter().map(|f| f.stack.count).sum(),
            orders: set
                .cfgs
                .get(&cell)
                .map_or_else(Vec::new, |c| c.orders.clone()),
        })
    }

    /// 请求桌方块。它不用装请求台模块，随时能下单。
    pub fn is_route_desk(&self, cell: BlockPos) -> bool {
        self.parts.get(&cell) == Some(&Part::RouteDesk)
    }

    /// 从节点 `cell` 看网络里现在能供的物品和件数（超出保留量的部分），按物品编号排。
    pub fn route_catalog(&self, cell: BlockPos) -> Vec<(u32, u32)> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        set.catalog(cell)
    }

    /// 调度网管里所有在途货现在的位置，给画面读。
    pub fn route_cargo(&self, now_ms: u64) -> Vec<super::NodeCargo> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        let parked = set.parked.iter().map(|(n, f)| (*n, f));
        set.runs
            .iter()
            .map(|r| (r.pos, &r.flights))
            .chain(parked)
            .flat_map(|(node, list)| {
                list.iter().filter_map(move |f| {
                    let (at, from, to, permille, cell_ms) = f.place(now_ms, node)?;
                    Some(super::NodeCargo {
                        node,
                        at,
                        from,
                        to,
                        permille,
                        cell_ms,
                        stack: f.stack,
                    })
                })
            })
            .collect()
    }

    /// 调度网管里在途货物的总数，含暂存的。
    pub(super) fn route_in_transit(&self) -> u32 {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        let live: u32 = set
            .runs
            .iter()
            .flat_map(|r| &r.flights)
            .map(|f| f.stack.count)
            .sum();
        live + set
            .parked
            .values()
            .flatten()
            .map(|f| f.stack.count)
            .sum::<u32>()
    }
}

/// 用 `slots` 个位置重建节点并按序装回 `plugs`。
fn rebuilt(slots: usize, plugs: Vec<Plug>) -> Result<WideNode, RouteError> {
    let mut node = WideNode::new(0);
    for _ in 0..slots.saturating_sub(BASE_SLOTS) {
        node.add_kit().map_err(RouteError::Node)?;
    }
    for p in plugs {
        node.insert(p).map_err(RouteError::Node)?;
    }
    Ok(node)
}
