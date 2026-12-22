//! 调度网的重建：世界里的调度节点、管和容器变了，就重新搜出每个节点的连通关系。
//!
//! 搜索沿用传输节点的管网广度遍历（`node_net`），只是终点换成别的调度节点，
//! 节点的容器可以是箱子也可以是机器的输入面。重建不丢货：旧节点管里的货先停放，
//! 同一格的新节点接着带走；节点方块没了的货交还调用方。

use super::route::{Link, RouteRun};
use super::*;
use mw_machine::Dropped;

impl Pipes {
    fn route_cells(&self) -> Vec<BlockPos> {
        self.parts
            .iter()
            .filter(|(_, p)| p.is_route())
            .map(|(&c, _)| c)
            .collect()
    }

    fn route_found<C: ChestAccess>(
        &self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
        cell: BlockPos,
    ) -> Option<node_net::Found> {
        let holds = |p: BlockPos| {
            factory.machines.machine_at(p).is_some() || chests.is_chest_block(world, p)
        };
        let is_route = |p: BlockPos| self.parts.get(&p).is_some_and(|p| p.is_route());
        self.search_ends(world, conduits, cell, &holds, &is_route)
    }

    /// 调度网占着的管格。直链扫描要绕开，免得同一批货被两套规则各搬一次。
    pub(super) fn route_covered<C: ChestAccess>(
        &self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
    ) -> BTreeSet<BlockPos> {
        self.route_cells()
            .into_iter()
            .filter_map(|c| self.route_found(world, conduits, factory, chests, c))
            .flat_map(|f| f.cells)
            .collect()
    }

    /// 重建全部调度节点。
    pub(super) fn rebuild_routes<C: ChestAccess>(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
    ) -> Vec<Dropped> {
        let now = factory.plant.now_ms();
        let mut runs = Vec::new();
        for cell in self.route_cells() {
            let Some(found) = self.route_found(world, conduits, factory, chests, cell) else {
                continue;
            };
            let store = match factory.machines.machine_at(found.source) {
                Some(id) => factory.sided_face(id, 0, mw_machine::face_toward(found.source, cell)),
                None => {
                    crate::site::endpoint::open(chests, world, found.source, cell).map(|(_, s)| s)
                }
            };
            let Some(store) = store else { continue };
            let links = found
                .dests
                .into_iter()
                .map(|r| Link {
                    to: r.pos,
                    allow: r.allow,
                    path: r.path,
                })
                .collect();
            runs.push(RouteRun::new(cell, store, links));
        }
        let mut set = self.routes.write().unwrap_or_else(|e| e.into_inner());
        let old: Vec<_> = set.runs.drain(..).collect();
        for r in old {
            set.parked.entry(r.pos).or_default().extend(r.flights);
        }
        for r in &mut runs {
            r.flights = set.parked.remove(&r.pos).unwrap_or_default();
        }
        if set.next_ms <= now {
            set.next_ms = now + super::route::ROUTE_INTERVAL_MS;
        }
        set.runs = runs;
        // 节点方块拆掉时货已转进 released；区块没载入的节点留着停放。
        std::mem::take(&mut set.released)
    }

    /// 节点方块拆了：设置作废，它管里的货交还调用方（下次重建时一并返回）。
    pub(super) fn forget_route(&mut self, pos: BlockPos) {
        let mut set = self.routes.write().unwrap_or_else(|e| e.into_inner());
        set.cfgs.remove(&pos);
        let mut lost = set.parked.remove(&pos).unwrap_or_default();
        for r in set.runs.iter_mut().filter(|r| r.pos == pos) {
            lost.append(&mut r.flights);
        }
        set.released.extend(lost.into_iter().map(|f| Dropped {
            pos,
            items: vec![(f.stack.item, f.stack.count)],
            fluids: Vec::new(),
        }));
    }
}
