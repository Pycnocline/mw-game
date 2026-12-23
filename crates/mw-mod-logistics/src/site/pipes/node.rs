//! 传输节点：贴在箱子上，每个间隔抽一包，按搜索顺序轮流投递给管网里能收的目的地。
//!
//! 目的地列表在拓扑、名单或上限变化时重算（见 `node_net`），之后每次抽取从指针位置开始，
//! 找第一个能收这包货的目的地，并把指针移到它的下一个；找不到时不扣货、不动指针。
//! 抽出的货不直接进目的地：它成为一包在途货，按路径和管档在管里走（见 `node_flight`），
//! 到点才进目的地；途中占着目的地的限量额度，到点放不下的退回源箱。

use super::node_run::{Dest, NodeRun};
use super::*;
use mw_logistics::conduit::Part;
use mw_logistics::logistics_transfer_nodes::{interval_ms, BOOST_MAX};
use mw_logistics::Blocked;
use mw_machine::Dropped;
use mw_power::{LoadReq, Power as Watts, PowerClient};

pub(super) const NODE_VERSION: u8 = 1;

/// 节点的可存设置与进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NodeCfg {
    pub kits: u8,
    pub ptr: u32,
    /// 下一次抽取的时间；0 表示还没排过，新建时按当前时间排。
    pub next_ms: u64,
}

/// 所有节点，作为一个工厂时钟客户端。
#[derive(Default)]
pub struct NodeSet {
    pub(super) runs: Vec<NodeRun>,
}

impl PowerClient for NodeSet {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.runs
            .iter()
            .flat_map(|r| {
                let next = (r.cfg.next_ms != 0).then_some(r.cfg.next_ms);
                next.into_iter()
                    .chain(r.flights.iter().map(|f| f.arrive_ms))
            })
            .filter(|&t| t > now_ms)
            .min()
    }

    fn deliver(&mut self, _: u64) {}

    fn step(&mut self, now_ms: u64, _: &[Watts]) {
        for r in &mut self.runs {
            loop {
                let arrival = r
                    .next_arrival()
                    .filter(|&i| r.flights[i].arrive_ms <= now_ms);
                let pull = (r.cfg.next_ms != 0 && r.cfg.next_ms <= now_ms).then_some(r.cfg.next_ms);
                match (arrival, pull) {
                    (Some(i), p) if p.is_none_or(|t| r.flights[i].arrive_ms <= t) => r.land(i),
                    (_, Some(t)) => {
                        r.cfg.next_ms += interval_ms(r.cfg.kits.min(BOOST_MAX));
                        r.pull(t);
                    }
                    _ => break,
                }
            }
        }
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

/// 工厂时钟持有的句柄；重建只换里面的内容。
pub(super) struct SharedNodes(pub(super) Shared<NodeSet>);

impl PowerClient for SharedNodes {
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

impl Pipes {
    /// 节点方块的位置。
    fn node_cells(&self) -> Vec<BlockPos> {
        self.parts
            .iter()
            .filter(|(_, p)| **p == Part::TransferNode)
            .map(|(&c, _)| c)
            .collect()
    }

    /// 设一个节点装的提速件数（0 到 3）。非节点方块拒绝。
    pub fn set_node_kits(&mut self, cell: BlockPos, kits: u8) -> Result<(), FilterError> {
        if !self.is_node(cell) || kits > BOOST_MAX {
            return Err(FilterError::NotAPipe);
        }
        let mut set = self.nodes.write().unwrap_or_else(|e| e.into_inner());
        let live = set.runs.iter_mut().find(|r| r.pos == cell);
        let cfg = match live {
            Some(run) => &mut run.cfg,
            None => self.node_cfg.entry(cell).or_default(),
        };
        if cfg.kits != kits {
            cfg.kits = kits;
            // 间隔变了，下一次抽取从重建时起重新排。
            cfg.next_ms = 0;
            self.dirty = true;
        }
        Ok(())
    }

    /// 这一格是不是传输节点。
    pub fn is_node(&self, cell: BlockPos) -> bool {
        self.parts.get(&cell) == Some(&Part::TransferNode)
    }

    /// 一个节点装的提速件数。
    pub fn node_kits(&self, cell: BlockPos) -> u8 {
        let set = self.nodes.read().unwrap_or_else(|e| e.into_inner());
        match set.runs.iter().find(|r| r.pos == cell) {
            Some(r) => r.cfg.kits,
            None => self.node_cfg.get(&cell).map_or(0, |c| c.kits),
        }
    }

    /// 一个节点现在的目的地（按投递顺序）和没动货的原因，给探测工具和窗口读。
    pub fn node_report(&self, cell: BlockPos) -> Option<(Vec<BlockPos>, Option<Blocked>)> {
        let set = self.nodes.read().unwrap_or_else(|e| e.into_inner());
        let r = set.runs.iter().find(|r| r.pos == cell)?;
        Some((r.dests.iter().map(|d| d.pos).collect(), r.waiting))
    }

    /// 所有节点负责的管格。直链扫描要绕开它们，免得同一批货被两套规则各搬一次。
    pub(super) fn node_covered<C: ChestAccess>(
        &self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
    ) -> BTreeSet<BlockPos> {
        self.node_cells()
            .into_iter()
            .filter_map(|c| self.search(world, conduits, factory, chests, c))
            .flat_map(|f| f.cells)
            .collect()
    }

    /// 重建全部节点：先记下旧的指针和时间，再按新拓扑搜索。
    pub(super) fn rebuild_nodes<C: ChestAccess>(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
    ) -> Vec<Dropped> {
        let mut set = self.nodes.write().unwrap_or_else(|e| e.into_inner());
        for r in set.runs.drain(..) {
            self.node_cfg.insert(r.pos, r.cfg);
            self.node_flights
                .entry(r.pos)
                .or_default()
                .extend(r.flights);
        }
        drop(set);
        let now = factory.plant.now_ms();
        let mut runs = Vec::new();
        for cell in self.node_cells() {
            let Some(found) = self.search(world, conduits, factory, chests, cell) else {
                continue;
            };
            let Some((_, source)) = crate::site::endpoint::open(chests, world, found.source, cell)
            else {
                continue;
            };
            let mut dests = Vec::new();
            for r in found.dests {
                let store = if let Some(id) = factory.machines.machine_at(r.pos) {
                    let side = r
                        .path
                        .last()
                        .and_then(|&(tail, _)| mw_machine::face_toward(r.pos, tail));
                    factory.sided_face(id, 0, side)
                } else {
                    r.path
                        .last()
                        .and_then(|&(tail, _)| {
                            crate::site::endpoint::open(chests, world, r.pos, tail)
                        })
                        .map(|(_, s)| s)
                };
                if let Some(store) = store {
                    dests.push(Dest {
                        pos: r.pos,
                        store,
                        allow: r.allow,
                        cap: r.cap,
                        path: r.path,
                    });
                }
            }
            let mut cfg = self.node_cfg.get(&cell).copied().unwrap_or_default();
            if cfg.next_ms == 0 {
                cfg.next_ms = now + interval_ms(cfg.kits);
            }
            if !dests.is_empty() {
                cfg.ptr %= dests.len() as u32;
            }
            runs.push(NodeRun {
                pos: cell,
                source,
                dests,
                cfg,
                waiting: None,
                refused: false,
                flights: self.node_flights.remove(&cell).unwrap_or_default(),
            });
        }
        self.node_cfg
            .retain(|c, _| self.parts.get(c) == Some(&Part::TransferNode));
        self.nodes.write().unwrap_or_else(|e| e.into_inner()).runs = runs;
        self.settle_flights()
    }
}
