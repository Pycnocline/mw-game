//! 待取的区块：挑哪个、什么时候不取。不含任何网络操作。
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
#[derive(Default)]
pub(super) struct Queue {
    pub(super) online: bool,
    pub(super) wanted: HashSet<ChunkPos>,
    refresh: VecDeque<(ChunkPos, Box<View>)>,
    /// 在途的区块；值为假表示结果作废。
    flying: HashMap<ChunkPos, bool>,
    refreshing: bool,
    urgent: Vec<ChunkPos>,
    pub(super) cooling: HashMap<ChunkPos, Instant>,
    pub(super) recent: HashMap<ChunkPos, Instant>,
    pub(super) center: Option<ChunkPos>,
    view: [u8; 2],
}

impl Queue {
    pub(super) fn want(&mut self, pos: ChunkPos, now: Instant) {
        if !self.flying.contains_key(&pos)
            && self.cooling.get(&pos).is_none_or(|&t| t <= now)
            && self.recent.get(&pos).is_none_or(|&t| t <= now)
        {
            self.wanted.insert(pos);
        }
    }

    pub(super) fn in_reach(&self, p: ChunkPos) -> bool {
        self.center.is_none_or(|c| {
            let [h, v] = self.view.map(u32::from);
            p.x.abs_diff(c.x) <= h && p.z.abs_diff(c.z) <= h && p.y.abs_diff(c.y) <= v
        })
    }

    /// 离玩家最近的一批待取区块，由近到远。范围外的直接丢掉：服务端不给，走近了主线程会再要。
    pub(super) fn next_new(&mut self) -> Vec<ChunkPos> {
        let Some(center) = self.center.filter(|_| self.online) else {
            return Vec::new();
        };
        let mut wanted = std::mem::take(&mut self.wanted);
        wanted.retain(|&p| self.in_reach(p));
        let far = |p: &ChunkPos| {
            let d = [p.x - center.x, p.y - center.y, p.z - center.z].map(i64::from);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], d)
        };
        let near = wanted.iter().any(|p| far(p).0 <= NEAR);
        let size = if near { NEAR_BATCH } else { BATCH };
        let mut best: Vec<_> = wanted.iter().copied().collect();
        if best.len() > size {
            best.select_nth_unstable_by_key(size, far);
            best.truncate(size);
        }
        best.sort_unstable_by_key(far);
        for p in &best {
            wanted.remove(p);
            self.flying.insert(*p, true);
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
            self.flying.insert(*p, true);
        }
        ready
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
            if !self.flying.contains_key(&pos) && self.in_reach(pos) {
                self.flying.insert(pos, true);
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
    pub(super) fn finish(&mut self, pos: ChunkPos, failed: Option<Duration>, now: Instant) -> bool {
        let keep = self.flying.remove(&pos).unwrap_or(false);
        match failed {
            Some(wait) => {
                self.cooling.insert(pos, now + wait);
            }
            None if keep => {
                self.recent.insert(pos, now + RECENT);
            }
            None => {}
        }
        keep
    }

    pub(super) fn handle(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Spawn { at, view, .. } => {
                self.online = true;
                self.center = Some(at);
                self.view = view;
                self.cooling.clear();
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
                self.refresh.retain(|(p, _)| *p != pos);
                if let Some(keep) = self.flying.get_mut(&pos) {
                    *keep = false;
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
