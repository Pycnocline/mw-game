//! 待取的区块：挑哪个、什么时候不取。不含任何网络操作。
use super::super::chunks::CooldownKind;
use super::Ask;
use mw_network::sync::View;
use mw_world::ChunkPos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// 一批带几个区块。区块压缩后平均只有一百来字节，往返长的线路上一批越多越快铺满。
pub(super) const BATCH: usize = mw_network::sync::MAX_BATCH;
/// 身边还缺区块时一批只带这么多，不等远处的载入，脚下和眼前先到。
pub(super) const NEAR_BATCH: usize = 32;
/// 多近算身边，按区块距离的平方。
const NEAR: i64 = 9;
/// 新区块同时在途几批。复查另占一批，不被载入地形拖住。
pub(super) const BATCHES: usize = 4;
/// 刚交出去的区块在这段时间里不重取，免得主线程安装前又要一遍。
pub(super) const RECENT: Duration = Duration::from_secs(1);

enum Flight {
    /// `unplaced`：发出时服务端还没确认过玩家在哪。
    New {
        keep: bool,
        urgent: bool,
        unplaced: bool,
    },
    Refresh {
        keep: bool,
    },
}

impl Flight {
    fn keep(&self) -> bool {
        match *self {
            Self::New { keep, .. } | Self::Refresh { keep } => keep,
        }
    }
    fn discard(&mut self) {
        match self {
            Self::New { keep, .. } | Self::Refresh { keep } => *keep = false,
        }
    }
}

pub(super) struct Cooling {
    until: Instant,
    kind: CooldownKind,
    retry: bool,
    urgent: bool,
}

#[derive(Default)]
pub(super) struct Queue {
    pub(super) online: bool,
    pub(super) wanted: HashSet<ChunkPos>,
    refresh: VecDeque<(ChunkPos, Box<View>)>,
    flying: HashMap<ChunkPos, Flight>,
    refreshing: bool,
    pub(super) urgent: Vec<ChunkPos>,
    pub(super) cooling: HashMap<ChunkPos, Cooling>,
    pub(super) recent: HashMap<ChunkPos, Instant>,
    pub(super) center: Option<ChunkPos>,
    pub(super) server_center: Option<ChunkPos>,
    view: [u8; 2],
}

impl Queue {
    pub(super) fn want(&mut self, pos: ChunkPos, now: Instant) {
        if !self.flying.contains_key(&pos)
            && self.cooling.get(&pos).is_none_or(|c| c.until <= now)
            && self.recent.get(&pos).is_none_or(|&t| t <= now)
        {
            self.wanted.insert(pos);
        }
    }

    fn in_reach_of(&self, origin: Option<ChunkPos>, p: ChunkPos) -> bool {
        origin.is_none_or(|c| {
            let [h, v] = self.view.map(u32::from);
            p.x.abs_diff(c.x) <= h && p.z.abs_diff(c.z) <= h && p.y.abs_diff(c.y) <= v
        })
    }

    fn in_server_reach(&self, p: ChunkPos) -> bool {
        self.in_reach_of(self.server_center.or(self.center), p)
    }
    fn in_client_reach(&self, p: ChunkPos) -> bool {
        self.in_reach_of(self.center.or(self.server_center), p)
    }
    #[cfg(test)]
    pub(super) fn mark_refresh_flying(&mut self, pos: ChunkPos) {
        self.flying.insert(pos, Flight::Refresh { keep: true });
    }

    /// 离玩家最近的一批待取区块，由近到远。保留客户端前缘但尚未被服务端确认的候选，
    /// 只派发服务端窗口内的区块，超出双方范围的直接丢弃。
    pub(super) fn next_new(&mut self) -> Vec<ChunkPos> {
        let Some(c) = self.center.or(self.server_center).filter(|_| self.online) else {
            return Vec::new();
        };
        let mut wanted = std::mem::take(&mut self.wanted);
        wanted.retain(|&p| self.in_client_reach(p) || self.in_server_reach(p));
        let far = |p: &ChunkPos| {
            let d = [p.x - c.x, p.y - c.y, p.z - c.z].map(i64::from);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], d)
        };
        let mut best: Vec<_> = wanted
            .iter()
            .copied()
            .filter(|&p| self.in_server_reach(p))
            .collect();
        let size = if best.iter().any(|p| far(p).0 <= NEAR) {
            NEAR_BATCH
        } else {
            BATCH
        };
        if best.len() > size {
            best.select_nth_unstable_by_key(size, far);
            best.truncate(size);
        }
        best.sort_unstable_by_key(far);
        for p in &best {
            wanted.remove(p);
            self.take_off(*p, false);
        }
        self.wanted = wanted;
        best
    }

    /// 刚改过、等着重取的区块。还有一份在途的等它回来再取。
    pub(super) fn next_urgent(&mut self) -> Vec<ChunkPos> {
        if !self.online {
            return Vec::new();
        }
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.urgent)
            .into_iter()
            .enumerate()
            .partition(|(i, p)| *i < BATCH && !self.flying.contains_key(p));
        self.urgent = waiting.into_iter().map(|(_, p)| p).collect();
        let ready: Vec<_> = ready.into_iter().map(|(_, p)| p).collect();
        for p in &ready {
            self.wanted.remove(p);
            self.take_off(*p, true);
        }
        ready
    }

    fn take_off(&mut self, pos: ChunkPos, urgent: bool) {
        let flight = Flight::New {
            keep: true,
            urgent,
            unplaced: self.server_center.is_none(),
        };
        self.flying.insert(pos, flight);
    }

    /// 下一批复查；上一批回来之前为空。
    pub(super) fn next_refresh(&mut self) -> Vec<(ChunkPos, Box<View>)> {
        let mut batch = Vec::new();
        if !self.online || self.refreshing {
            return batch;
        }
        while batch.len() < BATCH {
            let Some((pos, view)) = self.refresh.pop_front() else {
                break;
            };
            if !self.flying.contains_key(&pos) && self.in_server_reach(pos) {
                self.flying.insert(pos, Flight::Refresh { keep: true });
                batch.push((pos, view));
            }
        }
        self.refreshing = !batch.is_empty();
        batch
    }

    pub(super) fn refresh_done(&mut self) {
        self.refreshing = false;
    }

    /// 一个区块的结果回来了。返回结果是否还要。
    pub(super) fn finish(
        &mut self,
        pos: ChunkPos,
        failed: Option<(Duration, CooldownKind)>,
        now: Instant,
    ) -> bool {
        let flight = self.flying.remove(&pos);
        let keep = flight.as_ref().is_some_and(Flight::keep);
        match failed {
            Some((wait, kind)) if keep => {
                let (is_new, urgent, unplaced) = match flight {
                    Some(Flight::New {
                        urgent, unplaced, ..
                    }) => (true, urgent, unplaced),
                    _ => (false, false, false),
                };
                // 发出之后服务端才认了落点，这次拒绝已经过时，马上再要。之后走动时照常冷却：
                // 服务端始终不给的区块若每走一步都重来，会占掉别的区块的批次。
                let stale =
                    unplaced && self.server_center.is_some() && kind == CooldownKind::Rejected;
                let wait = if stale { Duration::ZERO } else { wait };
                let retry = is_new && kind != CooldownKind::Unreadable;
                self.cooling.insert(
                    pos,
                    Cooling {
                        until: now + wait,
                        kind,
                        retry,
                        urgent,
                    },
                );
            }
            None if keep => {
                self.recent.insert(pos, now + RECENT);
            }
            _ => {}
        }
        keep
    }

    fn requeue_cooled(&mut self, pos: ChunkPos, entry: Cooling) {
        if !entry.retry || self.flying.contains_key(&pos) || self.recent.contains_key(&pos) {
            return;
        }
        if entry.urgent {
            if !self.urgent.contains(&pos) {
                self.urgent.push(pos);
            }
        } else if self.in_client_reach(pos) || self.in_server_reach(pos) {
            self.wanted.insert(pos);
        }
    }

    /// 清理已过期的 `recent` 记录，并将冷却到期的可重试区块自动回流待取队列。
    pub(super) fn expire(&mut self, now: Instant) {
        self.recent.retain(|_, t| *t > now);
        self.end_cooling(|c| c.until <= now);
    }

    /// 让这些区块不再冷却，还要重试的排回去。
    fn end_cooling(&mut self, over: impl Fn(&Cooling) -> bool) {
        let cooling = self.cooling.iter().filter(|(_, c)| over(c));
        for pos in cooling.map(|(&p, _)| p).collect::<Vec<_>>() {
            if let Some(entry) = self.cooling.remove(&pos) {
                self.requeue_cooled(pos, entry);
            }
        }
    }

    pub(super) fn handle(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Spawn { at, view, .. } => {
                self.online = true;
                self.center = Some(at);
                self.server_center = Some(at);
                self.view = view;
                self.cooling.clear();
            }
            Ask::ServerCenter(at) => {
                self.server_center = Some(at);
                self.end_cooling(|c| c.kind == CooldownKind::Rejected);
            }
            Ask::Refresh(pos, view) => {
                if !self.refresh.iter().any(|(p, _)| *p == pos) {
                    self.refresh.push_back((pos, view));
                }
            }
            Ask::Urgent(pos) => {
                self.cooling.remove(&pos);
                self.recent.remove(&pos);
                if !self.urgent.contains(&pos) {
                    self.urgent.push(pos);
                }
            }
            Ask::Forget(pos) => {
                self.urgent.retain(|p| *p != pos);
                self.wanted.remove(&pos);
                self.recent.remove(&pos);
                self.cooling.remove(&pos);
                self.refresh.retain(|(p, _)| *p != pos);
                if let Some(flight) = self.flying.get_mut(&pos) {
                    flight.discard();
                }
            }
            Ask::Clear => {
                *self = Queue::default();
                return true;
            }
        }
        false
    }
}
