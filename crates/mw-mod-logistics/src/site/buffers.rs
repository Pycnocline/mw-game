//! 缓冲箱宿主：管线把货放进缓冲箱，缓冲箱按档位的固定速率把货排给相邻的箱子或机器。
//!
//! 排出按游戏时间每 250 毫秒一拍（规则见 `mw_logistics::logistics_misc_later`），作为工厂时钟的
//! 客户端推进，所以步长不同结果相同。目的地是六邻格里的箱子和机器，按坐标顺序轮流投递；缓冲箱
//! 之间不互相排货，免得来回倒。收不下的货原样留在缓冲箱里，一件不丢。
//! 排出进度（下一拍的时间、轮流指针）不存档，读档后从当前时间重新排拍。

use super::containers::ChestAccess;
use mw_logistics::client::Shared;
use mw_logistics::logistics_misc_later::{BUFFER_PER_S, BUFFER_TICK_MS};
use mw_logistics::store::ItemStore;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockPos, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

struct Run {
    tier: u8,
    source: Shared<dyn ItemStore>,
    dests: Vec<Shared<dyn ItemStore>>,
    ptr: usize,
    next_ms: u64,
}

#[derive(Default)]
struct RunSet {
    runs: BTreeMap<BlockPos, Run>,
}

impl PowerClient for RunSet {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.runs
            .values()
            .map(|r| r.next_ms)
            .filter(|&t| t > now_ms)
            .min()
    }

    fn step(&mut self, now_ms: u64, _: &[Power]) {
        for r in self.runs.values_mut() {
            while r.next_ms <= now_ms {
                r.next_ms += BUFFER_TICK_MS;
                r.beat();
            }
        }
    }
}

impl Run {
    /// 一拍：取这一档该排的量，从指针位置起找第一个收得下的目的地；收不下的退回缓冲箱。
    fn beat(&mut self) {
        let budget = BUFFER_PER_S[usize::from(self.tier)] * BUFFER_TICK_MS as u32 / 1_000;
        let Some(stack) = lock(&self.source).take_any(budget.max(1)) else {
            return;
        };
        let (mut left, n) = (stack, self.dests.len());
        for i in 0..n {
            let at = (self.ptr + i) % n;
            let put = lock(&self.dests[at]).give(left);
            if put > 0 {
                left.count -= put;
                self.ptr = (at + 1) % n;
                break;
            }
        }
        if left.count > 0 {
            lock(&self.source).give(left);
        }
    }
}

fn lock(s: &Shared<dyn ItemStore>) -> std::sync::RwLockWriteGuard<'_, dyn ItemStore + 'static> {
    s.write().unwrap_or_else(|e| e.into_inner())
}

struct SharedRuns(Shared<RunSet>);

impl PowerClient for SharedRuns {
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

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(now_ms, granted);
    }
}

/// 缓冲箱的位置表和排出进度。
pub struct Buffers {
    cells: BTreeMap<BlockPos, u8>,
    set: Shared<RunSet>,
    dirty: bool,
}

const SIDES: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [0, -1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [0, 1, 0],
    [1, 0, 0],
];

impl Buffers {
    /// 把排出客户端挂到工厂时钟上。
    pub fn new(factory: &mut Factory) -> Self {
        let set: Shared<RunSet> = Arc::new(RwLock::new(RunSet::default()));
        factory.plant.add_client(Box::new(SharedRuns(set.clone())));
        Self {
            cells: BTreeMap::new(),
            set,
            dirty: false,
        }
    }

    /// 在跑的缓冲箱数。
    pub fn count(&self) -> usize {
        self.set
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .runs
            .len()
    }

    /// 世界事件：记下缓冲箱的位置，有变化或附近的箱子机器变了就重算目的地。
    pub fn refresh<C: ChestAccess>(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        factory: &Factory,
        chests: &mut C,
    ) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    match chests.buffer_tier(new) {
                        Some(t) => self.cells.insert(pos, t),
                        None => self.cells.remove(&pos),
                    };
                    self.dirty = true;
                }
                WorldEvent::ChunkLoaded(c) => {
                    let ours = |b| chests.buffer_tier(b).is_some();
                    if let Some(chunk) = world.chunk(c).filter(|k| k.present().any(ours)) {
                        let origin = c.origin();
                        for (p, id) in chunk.iter() {
                            if let Some(t) = chests.buffer_tier(id) {
                                self.cells
                                    .insert(origin.offset([p.x.into(), p.y.into(), p.z.into()]), t);
                            }
                        }
                    }
                    self.dirty = true;
                }
                _ => {}
            }
        }
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let now = factory.plant.now_ms();
        let mut set = self.set.write().unwrap_or_else(|e| e.into_inner());
        let mut old = std::mem::take(&mut set.runs);
        for (&cell, &tier) in &self.cells {
            let Some((_, source)) = super::endpoint::open(chests, world, cell, cell) else {
                continue;
            };
            let mut dests = Vec::new();
            let mut around: Vec<BlockPos> = SIDES.iter().map(|d| cell.offset(*d)).collect();
            around.sort_unstable_by_key(|p| (p.x, p.y, p.z));
            for p in around {
                if self.cells.contains_key(&p) {
                    continue;
                }
                if let Some(id) = factory.machines.machine_at(p) {
                    dests.extend(factory.sided_face(id, 0, mw_machine::face_toward(p, cell)));
                } else if let Some((_, s)) = super::endpoint::open(chests, world, p, cell) {
                    dests.push(s);
                }
            }
            let (ptr, next_ms) = old
                .remove(&cell)
                .map_or((0, now + BUFFER_TICK_MS), |r| (r.ptr, r.next_ms));
            set.runs.insert(
                cell,
                Run {
                    tier,
                    source,
                    ptr: if dests.is_empty() {
                        0
                    } else {
                        ptr % dests.len()
                    },
                    dests,
                    next_ms,
                },
            );
        }
    }
}
