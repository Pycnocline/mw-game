//! 待取的区块：挑哪个、什么时候不取。不含任何网络操作。
use super::Ask;
use mw_network::sync::View;
use mw_world::ChunkPos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// 同时在途的区块数。须小于服务端每个玩家保留的场景回执条数（16）。
pub(super) const PARALLEL: usize = 12;
/// 还有新区块要取时，复查最多占几个。
const REFRESH_SHARE: usize = 3;
/// 刚交出去的区块在这段时间里不重取，免得主线程安装前又要一遍。
pub(super) const RECENT: Duration = Duration::from_secs(1);
#[derive(Default)]
pub(super) struct Queue {
    pub(super) online: bool,
    pub(super) wanted: HashSet<ChunkPos>,
    refresh: VecDeque<(ChunkPos, Box<View>)>,
    /// 在途的区块；值为假表示结果作废。
    flying: HashMap<ChunkPos, bool>,
    refreshing: HashSet<ChunkPos>,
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

    /// 离玩家最近的待取区块。范围外的直接丢掉：服务端不给，走近了主线程会再要。
    pub(super) fn nearest(&mut self) -> Option<ChunkPos> {
        let center = self.center?;
        let mut wanted = std::mem::take(&mut self.wanted);
        wanted.retain(|&p| self.in_reach(p));
        let far = |p: &ChunkPos| {
            let d = [p.x - center.x, p.y - center.y, p.z - center.z].map(i64::from);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], d)
        };
        let best = wanted.iter().copied().min_by_key(far);
        if let Some(p) = best {
            wanted.remove(&p);
        }
        self.wanted = wanted;
        best
    }

    /// 下一个要发出去的请求；`Some` 的基线表示复查。
    pub(super) fn next(&mut self) -> Option<(ChunkPos, Option<Box<View>>)> {
        if !self.online || self.flying.len() >= PARALLEL {
            return None;
        }
        if self.refreshing.len() < REFRESH_SHARE || self.wanted.is_empty() {
            while let Some((pos, view)) = self.refresh.pop_front() {
                if !self.flying.contains_key(&pos) && self.in_reach(pos) {
                    self.flying.insert(pos, true);
                    self.refreshing.insert(pos);
                    return Some((pos, Some(view)));
                }
            }
        }
        let pos = self.nearest()?;
        self.flying.insert(pos, true);
        Some((pos, None))
    }

    /// 一个请求回来了。返回结果是否还要。
    pub(super) fn finish(&mut self, pos: ChunkPos, failed: Option<Duration>, now: Instant) -> bool {
        self.refreshing.remove(&pos);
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
            Ask::Forget(pos) => {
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
