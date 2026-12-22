//! 断电记录仪：记下所连电网里机器停摆的时间、位置与原因。
//!
//! 只有世界里有记录仪时才工作：宿主把推进按游戏整秒切片，在每个边界调用一次采样，
//! 所以结果与推进步长无关。记录仪所连电网是它六邻格线缆节点所在的连通分量。

mod codec;

use mw_gridstore::power_monitoring_later::{OutageEvent, OutageReason, OutageRecorder};
use mw_machine::{Factory, MachineView, Status};
use mw_power::{TermStatus, Wait};
use mw_world::{BlockId, BlockPos, BlockRegistry, Face, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 记录仪的方块名。
const BLOCK: &str = "base:outage_recorder";
/// 窗口里最多列出的记录条数。
pub(crate) const SHOWN: usize = 8;
/// 每个记录仪最多留的条数（待平衡）：机器反复缺电时记录不会无限增长。
const KEPT: usize = 256;

#[derive(Default)]
pub(crate) struct OutageSite {
    kind: Option<BlockId>,
    at: BTreeMap<BlockPos, OutageRecorder>,
    /// 上次采样时停摆的机器；`None` 表示还没有基线，第一次采样只记基线不记事件。
    stalled: Option<BTreeSet<BlockPos>>,
}

/// 超过 [`KEPT`] 条时只留最新的那些。
fn trim(recorder: &mut OutageRecorder, now_ms: u64) {
    let mut list = recorder.view(now_ms);
    if list.len() <= KEPT {
        return;
    }
    list.truncate(KEPT);
    *recorder = OutageRecorder::new();
    for event in list.into_iter().rev() {
        recorder.record(event);
    }
}

/// 并查集找根。
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn reason(wait: Wait) -> OutageReason {
    match wait {
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => OutageReason::Blackout,
        _ => OutageReason::Paused,
    }
}

impl OutageSite {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            kind: blocks.lookup(BLOCK),
            ..Self::default()
        }
    }

    /// 世界里有没有记录仪；没有时宿主不切片也不采样。
    pub(crate) fn is_active(&self) -> bool {
        !self.at.is_empty()
    }

    pub(crate) fn is_at(&self, pos: BlockPos) -> bool {
        self.at.contains_key(&pos)
    }

    /// 认出记录仪位置；区块卸载不算拆除。须在机器入账之后调用。
    pub(crate) fn apply(&mut self, factory: &Factory, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if Some(new) == self.kind {
                        self.at.entry(pos).or_default();
                    } else {
                        self.at.remove(&pos);
                    }
                    // 机器拆了就忘掉它的停摆状态；只换外观不算。
                    if !factory.is_look_swap(old, new) {
                        if let Some(stalled) = &mut self.stalled {
                            stalled.remove(&pos);
                        }
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let (Some(kind), Some(chunk)) = (self.kind, world.chunk(c)) else {
                        continue;
                    };
                    // 绝大多数区块没有记录仪，先看调色板，不逐格扫。
                    if !chunk.palette().contains(&kind) {
                        self.at.retain(|p, _| p.chunk() != c);
                        continue;
                    }
                    let origin = c.origin();
                    let found: BTreeSet<BlockPos> = chunk
                        .iter()
                        .filter(|(_, b)| *b == kind)
                        .map(|(l, _)| origin.offset([l.x.into(), l.y.into(), l.z.into()]))
                        .collect();
                    self.at.retain(|p, _| p.chunk() != c || found.contains(p));
                    for pos in found {
                        self.at.entry(pos).or_default();
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if self.at.is_empty() {
            self.stalled = None;
        }
    }

    /// 在整秒边界采样一次：新停摆的机器记给同一电网里的记录仪。
    pub(crate) fn sample(&mut self, factory: &Factory, now_ms: u64) {
        let primed = self.stalled.is_some();
        let stalled = self.stalled.get_or_insert_with(BTreeSet::new);
        let mut fresh = Vec::new();
        for pos in factory.machines.positions() {
            let Some(id) = factory.machines.machine_at(pos) else {
                continue;
            };
            let machine = factory.plant.machine(id);
            match machine.status() {
                // 刚读档或刚放下、还没结算过：停没停还不知道，保持原样。
                Status::Paused(Wait::None) => {}
                Status::Paused(wait) => {
                    if stalled.insert(pos) && primed {
                        fresh.push((pos, machine.node(), reason(wait)));
                    }
                }
                _ => {
                    stalled.remove(&pos);
                }
            }
        }
        if fresh.is_empty() {
            return;
        }
        let spec = factory.plant.grid().spec();
        let mut parent: Vec<usize> = (0..spec.nodes).collect();
        for link in &spec.links {
            let (a, b) = (root(&mut parent, link.a), root(&mut parent, link.b));
            parent[a] = b;
        }
        for (&at, recorder) in &mut self.at {
            let nets: BTreeSet<usize> = Face::ALL
                .iter()
                .filter_map(|&f| factory.cable_node(at.neighbor(f)))
                .map(|n| root(&mut parent, n))
                .collect();
            for &(pos, node, reason) in &fresh {
                if node < parent.len() && nets.contains(&root(&mut parent, node)) {
                    recorder.record(OutageEvent {
                        at_ms: now_ms,
                        pos: [pos.x, pos.y, pos.z],
                        reason,
                    });
                }
            }
            trim(recorder, now_ms);
        }
    }

    /// `pos` 处记录仪最近的记录（最新在前，最多 [`SHOWN`] 条）；那里没有记录仪为 `None`。
    pub(crate) fn recent(&self, pos: BlockPos, now_ms: u64) -> Option<Vec<OutageEvent>> {
        let mut list = self.at.get(&pos)?.view(now_ms);
        list.truncate(SHOWN);
        Some(list)
    }
}

impl crate::FactoryState {
    /// `pos` 处是否立着断电记录仪。
    pub fn is_outage_recorder(&self, pos: BlockPos) -> bool {
        self.outage.is_at(pos)
    }
}
