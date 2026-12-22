//! 面件与信号电路的接口：信号件从它贴着的那一面送出，开关件从它贴着的那一面读入。
//!
//! 只有纯数据进出，不认识电路。取样和生效都落在 250 毫秒的拍点上，取到的值下一拍才生效，
//! 所以电路和工厂谁先推进、各推进多少（不超过一拍）都不改变结果。
//! 宿主没有电路时不开启，什么也不攒。

use super::signal::SignalSet;
use super::{CoverCfg, Covers};
use mw_logistics::logistics_machine_covers::TICK_MS;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 一个面的序号与所在格。
pub type FaceKey = (BlockPos, u8);

/// 面件要告诉电路的变化。先按 `faces` 登记，再按 `levels` 送强度。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverLinks {
    /// 接线面变过的格：信号件的面、开关件的面，按位。都为 0 是撤掉。
    pub faces: Vec<(BlockPos, u8, u8)>,
    /// 信号件的强度，连同它生效的游戏时刻，按时刻、再按格与面升序。
    pub levels: Vec<(u64, FaceKey, u8)>,
}

impl CoverLinks {
    /// 没有变化。
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty() && self.levels.is_empty()
    }
}

/// 还没交换的消息。
#[derive(Default)]
pub(super) struct Exchange {
    enabled: bool,
    /// 面件增减过的格。
    faces: BTreeSet<BlockPos>,
    levels: Vec<(u64, FaceKey, u8)>,
    /// 电路送来、还没到时刻的读数。
    inbox: BTreeMap<u64, BTreeMap<FaceKey, Option<u8>>>,
}

/// 一个开关件从电路得到的读数，`None` 是没有接线。
#[derive(Default)]
pub(super) struct Heard {
    pub(super) now: Option<u8>,
    pub(super) mail: Vec<(u64, Option<u8>)>,
}

fn next_beat(now_ms: u64) -> u64 {
    (now_ms / TICK_MS + 1) * TICK_MS
}

impl SignalSet {
    /// 记下一个信号件的新强度，下一拍起在电路里生效。
    pub(super) fn send(&mut self, key: FaceKey, level: u8) {
        if self.link.enabled {
            let at = next_beat(self.clock);
            self.link.levels.push((at, key, level));
        }
    }

    /// 收下已经到时刻的电路读数。
    pub(super) fn receive(&mut self, now_ms: u64) {
        while let Some(due) = self.link.inbox.first_entry() {
            if *due.key() > now_ms {
                return;
            }
            for (key, level) in due.remove() {
                match level {
                    Some(v) => self.wired.insert(key, v),
                    None => self.wired.remove(&key),
                };
            }
        }
    }

    /// 开关件没了，已有的和还在路上的读数都不要了。
    pub(super) fn unhear(&mut self, key: FaceKey) {
        self.wired.remove(&key);
        self.link.inbox.retain(|_, due| {
            due.remove(&key);
            !due.is_empty()
        });
    }

    pub(super) fn has_mail(&self) -> bool {
        !self.link.inbox.is_empty()
    }

    /// 一个开关件要存的读数：现在的，与各时刻起将要换成的。
    pub(super) fn heard(&self, key: FaceKey) -> Heard {
        let mail = self.link.inbox.iter();
        Heard {
            now: self.wired.get(&key).copied(),
            mail: mail
                .filter_map(|(&at, due)| Some((at, *due.get(&key)?)))
                .collect(),
        }
    }

    /// 读档：整体换掉各开关件的读数。
    pub(super) fn set_heard(&mut self, all: Vec<(FaceKey, Heard)>) {
        self.wired.clear();
        self.link.inbox.clear();
        for (key, heard) in all {
            self.wired.extend(heard.now.map(|v| (key, v)));
            for (at, level) in heard.mail {
                let due = self.link.inbox.entry(at).or_default();
                due.insert(key, level);
            }
        }
    }
}

impl Covers {
    /// 有没有晚于 `latest_ms` 才生效的读数。
    pub fn hears_after(&self, latest_ms: u64) -> bool {
        let set = self.signals.read().unwrap_or_else(|e| e.into_inner());
        let last = set.link.inbox.keys().next_back();
        last.is_some_and(|&at| at > latest_ms)
    }

    /// 作废晚于 `latest_ms` 才生效的读数。
    pub fn unhear_after(&mut self, latest_ms: u64) {
        let mut set = self.signals_mut();
        set.link.inbox.retain(|&at, _| at <= latest_ms);
    }

    /// 开始与电路交换信号，返回现有的全部面件。读档后也用它重新对齐，`now_ms` 是工厂的当前时刻。
    pub fn open_links(&mut self, now_ms: u64) -> CoverLinks {
        {
            let mut set = self.signals_mut();
            set.link.enabled = true;
            set.link.levels.clear();
            set.link.faces.extend(self.faces.keys().copied());
        }
        self.signals_mut().clock = now_ms;
        self.take_links()
    }

    /// 某格的面件增减过。
    pub(super) fn note_link(&mut self, pos: BlockPos) {
        let mut set = self.signals_mut();
        if set.link.enabled {
            set.link.faces.insert(pos);
        }
    }

    /// 有没有要告诉电路的变化。
    pub fn has_links(&self) -> bool {
        let set = self.signals.read().unwrap_or_else(|e| e.into_inner());
        !(set.link.faces.is_empty() && set.link.levels.is_empty())
    }

    /// 取走要告诉电路的变化。
    ///
    /// 登记过的格连同现有强度一起重报，时刻与最近一拍送出的相同。
    pub fn take_links(&mut self) -> CoverLinks {
        let (cells, mut levels) = {
            let mut set = self.signals_mut();
            let link = &mut set.link;
            if link.faces.is_empty() && link.levels.is_empty() {
                return CoverLinks::default();
            }
            let cells = std::mem::take(&mut link.faces);
            (cells, std::mem::take(&mut link.levels))
        };
        let mut faces = Vec::with_capacity(cells.len());
        for pos in cells {
            let (mut outs, mut ins) = (0, 0);
            for (face, cfg) in self.at(pos) {
                match cfg {
                    CoverCfg::Signal(_) => outs |= 1 << face,
                    CoverCfg::Switch(_) => ins |= 1 << face,
                    _ => {}
                }
            }
            faces.push((pos, outs, ins));
            let set = self.signals.read().unwrap_or_else(|e| e.into_inner());
            for face in (0..super::FACES).filter(|f| outs & (1 << f) != 0) {
                if let Some(&v) = set.levels.get(&(pos, face)) {
                    levels.push((next_beat(set.clock), (pos, face), v));
                }
            }
        }
        // 同一刻同一面以后来的为准，不能打乱。
        levels.sort_by_key(|l| (l.0, l.1));
        CoverLinks { faces, levels }
    }

    /// 电路在某个开关件那一面的读数，从 `at_ms` 起生效；`None` 是那一面没有接线。
    pub fn feed_link(&mut self, at_ms: u64, pos: BlockPos, face: u8, level: Option<u8>) {
        let wants = matches!(self.get(pos, face), Some(CoverCfg::Switch(_)));
        if wants {
            let mut set = self.signals_mut();
            if !set.is_active() {
                set.next_ms = at_ms.div_ceil(TICK_MS) * TICK_MS;
            }
            let due = set.link.inbox.entry(at_ms).or_default();
            due.insert((pos, face), level);
        }
    }
}
