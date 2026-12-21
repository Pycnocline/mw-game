//! 传输节点：贴在箱子上，每个间隔抽一包，按搜索顺序轮流投递给管网里能收的目的地。
//!
//! 目的地列表在拓扑、名单或上限变化时重算（见 `node_net`），之后每次抽取从指针位置开始，
//! 找第一个能收这包货的目的地，并把指针移到它的下一个；找不到时不扣货、不动指针。
//! 第一版投递是即时的：货从箱子直接进目的地，不在管里行进，管里行进时间留给后续。

use super::*;
use mw_logistics::belt::PACKET;
use mw_logistics::conduit::Part;
use mw_logistics::logistics_transfer_nodes::{interval_ms, BOOST_MAX};
use mw_logistics::{Blocked, Stack};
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

struct Dest {
    pos: BlockPos,
    store: Shared<dyn ItemStore>,
    allow: Vec<Vec<u32>>,
    cap: Option<u32>,
}

impl Dest {
    /// 这件物品还能送几件：不在名单里是 0，限量管按已有数量算剩余。
    fn room(&self, item: u32) -> u32 {
        if self.allow.iter().any(|l| !l.contains(&item)) {
            return 0;
        }
        let Some(cap) = self.cap else { return u32::MAX };
        let held = self
            .store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .held(item)
            .unwrap_or(0);
        cap.saturating_sub(held)
    }
}

pub(super) struct NodeRun {
    pub(super) pos: BlockPos,
    source: Shared<dyn ItemStore>,
    dests: Vec<Dest>,
    pub(super) cfg: NodeCfg,
    waiting: Option<Blocked>,
}

impl NodeRun {
    fn pull(&mut self) {
        let n = self.dests.len();
        let mut src = self.source.write().unwrap_or_else(|e| e.into_inner());
        if n == 0 {
            self.waiting = Some(Blocked::ReceiverFull);
            return;
        }
        let mut saw_cargo = false;
        for k in 0..n {
            let at = (self.cfg.ptr as usize + k) % n;
            let d = &self.dests[at];
            let Some(got) = src.take(PACKET, &|i| d.room(i) > 0) else {
                continue;
            };
            saw_cargo = true;
            let room = d.room(got.item);
            let send = Stack {
                count: got.count.min(room),
                ..got
            };
            let took = d
                .store
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(send);
            if took < got.count {
                src.give(Stack {
                    count: got.count - took,
                    ..got
                });
            }
            if took > 0 {
                self.cfg.ptr = ((at + 1) % n) as u32;
                self.waiting = None;
                return;
            }
        }
        self.waiting = Some(if saw_cargo {
            Blocked::ReceiverFull
        } else {
            Blocked::SourceEmpty
        });
    }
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
            .map(|r| r.cfg.next_ms)
            .filter(|&t| t > now_ms)
            .min()
    }

    fn deliver(&mut self, _: u64) {}

    fn step(&mut self, now_ms: u64, _: &[Watts]) {
        for r in &mut self.runs {
            while r.cfg.next_ms != 0 && r.cfg.next_ms <= now_ms {
                r.cfg.next_ms += interval_ms(r.cfg.kits.min(BOOST_MAX));
                r.pull();
            }
        }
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
    ) {
        let mut set = self.nodes.write().unwrap_or_else(|e| e.into_inner());
        for r in set.runs.drain(..) {
            self.node_cfg.insert(r.pos, r.cfg);
        }
        drop(set);
        let now = factory.plant.now_ms();
        let mut runs = Vec::new();
        for cell in self.node_cells() {
            let Some(found) = self.search(world, conduits, factory, chests, cell) else {
                continue;
            };
            let Some((_, source)) = chests.chest_endpoint(world, found.source) else {
                continue;
            };
            let mut dests = Vec::new();
            for r in found.dests {
                let store = if let Some(id) = factory.machines.machine_at(r.pos) {
                    factory.machine_face_range(id, 0)
                } else {
                    chests.chest_endpoint(world, r.pos).map(|(_, s)| s)
                };
                if let Some(store) = store {
                    dests.push(Dest {
                        pos: r.pos,
                        store,
                        allow: r.allow,
                        cap: r.cap,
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
            });
        }
        self.node_cfg
            .retain(|c, _| self.parts.get(c) == Some(&Part::TransferNode));
        self.nodes.write().unwrap_or_else(|e| e.into_inner()).runs = runs;
    }
}
