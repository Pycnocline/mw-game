//! 状态与改动入口。推进在 `tick.rs`，查询在 `load.rs`。

use std::collections::{BTreeMap, BTreeSet};

use crate::load::{Limit, Meter};
use crate::queue::{Fifo, Item, KeyMap};
use crate::{Boundary, Capacity, Priority, Request, ZoneId};

pub(crate) const CLASSES: usize = 3;

/// 一档队列。`blocked` 是还没拿到调度位的请求，单独放，免得每刻扫过它们。
#[derive(Clone, Default)]
pub(crate) struct Queue {
    pub ready: Fifo,
    pub blocked: Fifo,
}

#[derive(Clone, Default)]
pub(crate) struct Zone {
    pub cap: Capacity,
    pub queues: [Queue; CLASSES],
    pub queued: usize,
    pub slots_used: u32,
    pub meter: Meter,
    pub limit: Limit,
    /// 上一次借到算力的刻号。越久没借到的分区越先借。进存档。
    pub borrowed_at: u64,
}

#[derive(Clone, Copy)]
pub(crate) enum Place {
    Queued {
        zone: ZoneId,
        class: usize,
        seq: u64,
    },
    /// 已做完，仍占着调度位。
    Held { zone: ZoneId },
}

/// 全部分区的队列。见[包说明](crate)。
#[derive(Clone, Default)]
pub struct Scheduler {
    pub(crate) zones: BTreeMap<ZoneId, Zone>,
    /// 有排队请求的分区。
    pub(crate) busy: BTreeSet<ZoneId>,
    /// 只按标识查找；要按顺序遍历时先排序。
    pub(crate) places: KeyMap<Place>,
    pub(crate) boundaries: Vec<Boundary>,
    /// 每个分区的相邻分区与边界口下标，按相邻分区编号排序。
    pub(crate) adjacent: BTreeMap<ZoneId, Vec<(ZoneId, usize)>>,
    /// 已处理到的刻号。
    pub(crate) tick: u64,
    pub(crate) seq: u64,
}

fn class_index(class: Priority) -> usize {
    match class {
        Priority::Protected => 0,
        Priority::Normal => 1,
        Priority::Background => 2,
    }
}

impl Scheduler {
    /// 空调度器，时刻为 0。
    pub fn new() -> Self {
        Self::default()
    }

    /// 新增分区或改它的容量，排队的请求保留。
    pub fn set_zone(&mut self, id: ZoneId, cap: Capacity) {
        self.zones.entry(id).or_default().cap = cap;
    }

    /// 删掉分区，返回它还没做完的请求（花费为剩余份数，按提交先后）。占着的调度位一并作废。
    /// 分区合并时应先用 [`Self::retarget`] 挪走请求。
    pub fn remove_zone(&mut self, id: ZoneId) -> Vec<Request> {
        let Some(zone) = self.zones.remove(&id) else {
            return Vec::new();
        };
        self.busy.remove(&id);
        let mut left = Vec::new();
        for (class, queue) in zone.queues.iter().enumerate() {
            let class = [Priority::Protected, Priority::Normal, Priority::Background][class];
            for item in queue.ready.iter().chain(queue.blocked.iter()) {
                left.push((
                    item.seq,
                    Request {
                        key: item.key,
                        cost: item.left,
                        class,
                        slot: item.slot,
                    },
                ));
            }
        }
        self.places.retain(|_, place| match *place {
            Place::Queued { zone, .. } | Place::Held { zone } => zone != id,
        });
        left.sort_by_key(|(seq, _)| *seq);
        left.into_iter().map(|(_, r)| r).collect()
    }

    /// 换掉全部边界口。同一对分区的多个边界口各算各的上限。
    pub fn set_boundaries(&mut self, boundaries: Vec<Boundary>) {
        self.adjacent.clear();
        for (i, b) in boundaries.iter().enumerate() {
            if b.open && b.units > 0 && b.a != b.b {
                self.adjacent.entry(b.a).or_default().push((b.b, i));
                self.adjacent.entry(b.b).or_default().push((b.a, i));
            }
        }
        for list in self.adjacent.values_mut() {
            list.sort_unstable();
        }
        self.boundaries = boundaries;
    }

    /// 提交请求。分区不存在，或同一标识还在排队、占位时返回 `false`。
    pub fn submit(&mut self, zone: ZoneId, request: Request) -> bool {
        if self.places.contains_key(&request.key) || !self.zones.contains_key(&zone) {
            return false;
        }
        let item = Item {
            seq: self.seq,
            key: request.key,
            left: request.cost.max(1),
            slot: request.slot,
            since: self.tick,
            given: (0, 0),
        };
        self.seq += 1;
        self.insert(zone, class_index(request.class), item);
        true
    }

    fn insert(&mut self, zone: ZoneId, class: usize, item: Item) {
        let target = self.zones.get_mut(&zone).expect("caller checked the zone");
        let queue = &mut target.queues[class];
        if item.slot {
            queue.blocked.insert(item);
        } else {
            queue.ready.insert(item);
        }
        target.queued += 1;
        self.busy.insert(zone);
        let seq = item.seq;
        self.places
            .insert(item.key, Place::Queued { zone, class, seq });
    }

    /// 把排队或占位的请求挪到另一分区，保留进度和原先后。占着的位跟着走，
    /// 目标分区可能暂时超额，超额期间不再发新位。
    pub fn retarget(&mut self, key: u64, to: ZoneId) -> bool {
        let Some(&place) = self.places.get(&key) else {
            return false;
        };
        if !self.zones.contains_key(&to) {
            return false;
        }
        match place {
            Place::Held { zone } => {
                if let Some(z) = self.zones.get_mut(&zone) {
                    z.slots_used -= 1;
                }
                self.zones.get_mut(&to).expect("checked above").slots_used += 1;
                self.places.insert(key, Place::Held { zone: to });
            }
            Place::Queued { zone, class, seq } => {
                let (item, held) = self.take(zone, class, seq);
                if held {
                    let target = self.zones.get_mut(&to).expect("checked above");
                    target.slots_used += 1;
                    target.queues[class].ready.insert(item);
                    target.queued += 1;
                    self.busy.insert(to);
                    self.places.insert(
                        key,
                        Place::Queued {
                            zone: to,
                            class,
                            seq,
                        },
                    );
                } else {
                    self.insert(to, class, item);
                }
            }
        }
        true
    }

    /// 从队列里摘下一条，归还它占的位。返回它原先是否占位。
    fn take(&mut self, zone: ZoneId, class: usize, seq: u64) -> (Item, bool) {
        let z = self.zones.get_mut(&zone).expect("placed in a live zone");
        let queue = &mut z.queues[class];
        let (item, held) = match queue.ready.remove(seq) {
            Some(item) => (item, item.slot),
            None => (
                queue.blocked.remove(seq).expect("placed in this queue"),
                false,
            ),
        };
        if held {
            z.slots_used -= 1;
        }
        z.queued -= 1;
        if z.queued == 0 {
            self.busy.remove(&zone);
        }
        (item, held)
    }

    /// 撤掉排队中的请求，或归还它占的位。
    pub fn cancel(&mut self, key: u64) -> bool {
        match self.places.get(&key).copied() {
            Some(Place::Queued { zone, class, seq }) => {
                self.take(zone, class, seq);
                self.places.remove(&key);
                true
            }
            Some(Place::Held { .. }) => self.release(key),
            None => false,
        }
    }

    /// 归还做完的请求占的调度位。还在排队的请求用 [`Self::cancel`]。
    pub fn release(&mut self, key: u64) -> bool {
        let Some(&Place::Held { zone }) = self.places.get(&key) else {
            return false;
        };
        self.places.remove(&key);
        if let Some(z) = self.zones.get_mut(&zone) {
            z.slots_used -= 1;
        }
        true
    }
}
