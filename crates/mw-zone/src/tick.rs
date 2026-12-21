//! 按刻推进：本区先做，再一跳借用。

use std::collections::BTreeMap;

use crate::load::Limit;
use crate::scheduler::{Place, Scheduler, Zone, CLASSES};
use crate::{Done, ZoneId, TICK_MS};

impl Zone {
    fn free_slot(&self) -> bool {
        self.slots_used < self.cap.slots
    }

    /// 有不缺调度位的请求。
    pub(crate) fn workable(&self) -> bool {
        let free = self.free_slot();
        self.queues
            .iter()
            .any(|q| !q.ready.is_empty() || (free && !q.blocked.is_empty()))
    }
}

/// 一次服务的结果。
struct Served {
    used: u32,
    /// 因算力用完而停下，仍有请求可做。
    starved: bool,
}

impl Scheduler {
    /// 下一次需要推进的时刻。没有能做的请求时返回 `None`。
    pub fn next_event_ms(&self) -> Option<u64> {
        self.busy
            .iter()
            .any(|id| self.can_progress(*id))
            .then(|| (self.tick + 1) * TICK_MS)
    }

    fn can_progress(&self, id: ZoneId) -> bool {
        let zone = &self.zones[&id];
        zone.workable()
            && (zone.cap.units > 0
                || self.adjacent.get(&id).is_some_and(|near| {
                    near.iter()
                        .any(|(n, _)| self.zones.get(n).is_some_and(|z| z.cap.units > 0))
                }))
    }

    /// 处理到 `now_ms` 为止的全部刻边界，做完的请求按先后追加到 `done`。
    /// 早于已处理时刻的调用没有效果。
    pub fn advance(&mut self, now_ms: u64, done: &mut Vec<Done>) {
        let target = now_ms / TICK_MS;
        while self.tick < target {
            if self.next_event_ms().is_none() {
                self.tick = target;
                return;
            }
            self.tick += 1;
            self.step(done);
        }
    }

    fn step(&mut self, done: &mut Vec<Done>) {
        let tick = self.tick;
        let ids: Vec<ZoneId> = self.busy.iter().copied().collect();
        // 各区自己的余力。没有积压的分区余力就是全部算力，用到时再填。
        let mut spare: BTreeMap<ZoneId, u32> = BTreeMap::new();
        let mut starved = Vec::new();
        for &id in &ids {
            let units = self.zones[&id].cap.units;
            let served = self.serve(id, units, done);
            spare.insert(id, units - served.used);
            let zone = self.zones.get_mut(&id).expect("busy zone");
            zone.meter.own(tick, served.used);
            zone.limit = Limit::None;
            if served.starved || (units == 0 && zone.workable()) {
                starved.push(id);
            }
        }
        if starved.is_empty() {
            return self.mark_slots(&ids);
        }
        let mut crossed: BTreeMap<usize, u32> = BTreeMap::new();
        // 先后只取决于各借用方自己的历史，无关分区的忙闲影响不到。
        starved.sort_by_key(|id| (self.zones[id].borrowed_at, *id));
        for id in starved {
            let mut throttled = false;
            let mut hungry = true;
            let near = self.adjacent.get(&id).cloned().unwrap_or_default();
            for (neighbor, edge) in near {
                let Some(zone) = self.zones.get(&neighbor) else {
                    continue;
                };
                let have = *spare.entry(neighbor).or_insert(zone.cap.units);
                if have == 0 {
                    continue;
                }
                let room = self.boundaries[edge].units - crossed.get(&edge).copied().unwrap_or(0);
                let give = have.min(room);
                let served = self.serve(id, give, done);
                if served.used > 0 {
                    *spare.get_mut(&neighbor).expect("filled above") -= served.used;
                    *crossed.entry(edge).or_default() += served.used;
                    let lender = self.zones.get_mut(&neighbor).expect("checked above");
                    lender.meter.lent(tick, served.used);
                    let zone = self.zones.get_mut(&id).expect("busy zone");
                    zone.meter.borrowed(tick, served.used);
                    zone.borrowed_at = tick;
                }
                hungry = served.starved || (give == 0 && self.zones[&id].workable());
                if !hungry {
                    break;
                }
                throttled |= room < have;
            }
            if hungry {
                let zone = self.zones.get_mut(&id).expect("busy zone");
                zone.limit = if throttled {
                    Limit::Boundary
                } else {
                    Limit::Capacity
                };
            }
        }
        self.mark_slots(&ids);
    }

    /// 只剩等位请求的分区记为“调度位满”。
    fn mark_slots(&mut self, ids: &[ZoneId]) {
        for id in ids {
            let zone = self.zones.get_mut(id).expect("busy zone");
            if zone.queued > 0 && !zone.workable() {
                zone.limit = Limit::Slots;
            }
        }
    }

    /// 用至多 `budget` 份做分区 `id` 的请求。
    fn serve(&mut self, id: ZoneId, budget: u32, done: &mut Vec<Done>) -> Served {
        let tick = self.tick;
        let zone = self.zones.get_mut(&id).expect("busy zone");
        let cap = zone.cap.per_request.max(1);
        let mut left = budget;
        let mut starved = false;
        for class in 0..CLASSES {
            // 就绪和等位两队按提交序号合并着往后走。
            let (mut r, mut w) = (0, 0);
            loop {
                let free = zone.free_slot();
                let queue = &mut zone.queues[class];
                let ready = queue.ready.at(r).map(|i| i.seq);
                let blocked = free.then(|| queue.blocked.at(w)).flatten().map(|i| i.seq);
                let waiting = match (ready, blocked) {
                    (None, None) => break,
                    (Some(a), Some(b)) => b < a,
                    (None, Some(_)) => true,
                    (Some(_), None) => false,
                };
                let (set, index) = if waiting {
                    (&mut queue.blocked, w)
                } else {
                    (&mut queue.ready, r)
                };
                let item = set.at_mut(index);
                let had = if item.given.0 == tick {
                    item.given.1
                } else {
                    0
                };
                let want = item.left.min(cap.saturating_sub(had));
                if want == 0 {
                    if waiting {
                        w += 1;
                    } else {
                        r += 1;
                    }
                    continue;
                }
                if left == 0 {
                    starved = true;
                    break;
                }
                let n = want.min(left);
                left -= n;
                item.left -= n;
                item.given = (tick, had + n);
                let item = *item;
                if waiting {
                    queue.blocked.remove_at(w);
                    queue.ready.insert(item);
                    zone.slots_used += 1;
                }
                if item.left == 0 {
                    queue.ready.remove_at(r);
                    zone.queued -= 1;
                    if item.slot {
                        self.places.insert(item.key, Place::Held { zone: id });
                    } else {
                        self.places.remove(&item.key);
                    }
                    done.push(Done {
                        key: item.key,
                        zone: id,
                        at_ms: tick * TICK_MS,
                    });
                } else if had + n < cap {
                    // 还能再拿，只是算力用完了。
                    starved = true;
                    break;
                } else {
                    r += 1;
                }
            }
            if starved {
                break;
            }
        }
        if zone.queued == 0 {
            self.busy.remove(&id);
        }
        Served {
            used: budget - left,
            starved,
        }
    }
}
