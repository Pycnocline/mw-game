//! 谐质与研究（上）：合谐合成器、研究样本与解锁、谐质瓶、谐锅、谐工作台额外谐质、读数牌。
//!
//! 全部整数运算、只用游戏时间；物品用字符串键，不读世界。数值来自登记册说明列，
//! 标“提议”的数值在分片里标 `provisional`。

use crate::essence::{Essence, Spectrum};
use crate::field::Zone;
use std::collections::{BTreeMap, BTreeSet};

/// 合成器一次合成产出的合谐数量。
pub const MIX_OUT: u32 = 2;
/// 合成器一次合成的耗时，毫秒（提议）。
pub const MIX_MS: u64 = 1000;
/// 合成器一次合成耗能（提议）。
pub const MIX_ENERGY: u64 = 5;
/// 一只谐质瓶的容量，谐（提议）。
pub const VIAL_CAP: u32 = 16;
/// 谐锅同时容纳的谐质种类数。
pub const POT_KINDS: usize = 4;
/// 谐锅每种谐质的容量。
pub const POT_KIND_CAP: u32 = 20;

/// 由两种不同基谐合成的合谐；顺序无关，同种或含合谐时为 `None`。合谐不可拆回基谐。
pub fn mix(a: Essence, b: Essence) -> Option<Essence> {
    if !a.is_base() || !b.is_base() || a == b {
        return None;
    }
    Essence::ALL
        .into_iter()
        .find(|e| matches!(e.parts(), Some(p) if p == (a, b) || p == (b, a)))
}

/// 合谐是否可以拆回基谐：任何谐质都不行。
pub fn splits_to_base(_essence: Essence) -> bool {
    false
}

/// 谐质合成器：两种基谐各 1 谐合成 2 谐合谐，输入输出各有容量，满仓不开工。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mixer {
    target: Essence,
    cap: u32,
    /// 仓内已有的基谐与合谐。
    pub store: Spectrum,
    progress_ms: u64,
    running: bool,
}

impl Mixer {
    /// 新建合成器，`target` 必须是合谐，`cap` 是每种谐质的仓容。
    pub fn new(target: Essence, cap: u32) -> Option<Mixer> {
        target.parts()?;
        Some(Mixer {
            target,
            cap,
            store: Spectrum::default(),
            progress_ms: 0,
            running: false,
        })
    }

    /// 从管道收入基谐，返回因满仓没收下的数量。
    pub fn feed(&mut self, e: Essence, n: u32) -> u32 {
        let (a, b) = self.target.parts().unwrap_or((e, e));
        if e != a && e != b {
            return n;
        }
        let take = n.min(self.cap.saturating_sub(self.store[e]));
        self.store[e] += take;
        n - take
    }

    /// 向输出管道取出合谐，返回实际取出量。
    pub fn drain(&mut self, n: u32) -> u32 {
        let got = n.min(self.store[self.target]);
        self.store[self.target] -= got;
        got
    }

    fn try_start(&mut self, energy: &mut u64) -> bool {
        let (a, b) = self.target.parts().unwrap_or((self.target, self.target));
        let room = self.store[self.target] + MIX_OUT <= self.cap;
        if self.store[a] == 0 || self.store[b] == 0 || !room || *energy < MIX_ENERGY {
            return false;
        }
        self.store[a] -= 1;
        self.store[b] -= 1;
        *energy -= MIX_ENERGY;
        self.running = true;
        true
    }

    /// 推进 `dt_ms` 毫秒，开工时从 `energy` 扣 5。分多次推进与一次推进结果相同。
    pub fn step(&mut self, dt_ms: u64, energy: &mut u64) {
        let mut left = dt_ms;
        while left > 0 {
            if !self.running && !self.try_start(energy) {
                return;
            }
            let d = left.min(MIX_MS - self.progress_ms);
            self.progress_ms += d;
            left -= d;
            if self.progress_ms == MIX_MS {
                self.store[self.target] += MIX_OUT;
                self.progress_ms = 0;
                self.running = false;
            }
        }
    }
}

/// 研究进度：已登记样本（团队共享）与已解锁研究项。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Research {
    samples: BTreeMap<String, Spectrum>,
    unlocked: BTreeSet<String>,
}

impl Research {
    /// 登记首次析谐某物品的样本；已登记过的返回 `false`，不重复计入。
    pub fn register(&mut self, item: &str, spectrum: Spectrum) -> bool {
        self.samples.insert(item.to_string(), spectrum).is_none()
    }

    /// 已登记的样本数量。
    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    /// 全部样本按谐谱合计。
    pub fn total(&self) -> Spectrum {
        let mut sum = Spectrum::default();
        self.samples.values().for_each(|s| sum.add(s, 1));
        sum
    }

    /// 样本合计相对 `need` 的缺口，空表示可以解锁。
    pub fn missing(&self, need: &Spectrum) -> Spectrum {
        let have = self.total();
        let mut m = Spectrum::default();
        for e in Essence::ALL {
            m[e] = need[e].saturating_sub(have[e]);
        }
        m
    }

    /// 在研究台确认解锁；样本不够时返回缺口且不改状态，已解锁的重复确认无副作用。
    pub fn unlock(&mut self, id: &str, need: &Spectrum) -> Result<(), Spectrum> {
        let m = self.missing(need);
        if !m.is_empty() {
            return Err(m);
        }
        self.unlocked.insert(id.to_string());
        Ok(())
    }

    /// 研究项是否已解锁。
    pub fn is_unlocked(&self, id: &str) -> bool {
        self.unlocked.contains(id)
    }

    /// 全部已登记样本，按物品键升序（供宿主存档与视图）。
    pub fn samples(&self) -> &BTreeMap<String, Spectrum> {
        &self.samples
    }

    /// 全部已解锁研究项，升序。
    pub fn unlocked(&self) -> &BTreeSet<String> {
        &self.unlocked
    }

    /// 从存档还原。
    pub fn restore(samples: BTreeMap<String, Spectrum>, unlocked: BTreeSet<String>) -> Self {
        Self { samples, unlocked }
    }
}

/// 一只手提谐质瓶：16 谐、只装一种。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vial {
    kind: Option<Essence>,
    amount: u32,
}

impl Vial {
    /// 装入谐质，返回没装下的量；已装别种或空装时按规则拒绝。
    pub fn fill(&mut self, e: Essence, n: u32) -> u32 {
        if self.kind.is_some_and(|k| k != e) {
            return n;
        }
        let take = n.min(VIAL_CAP - self.amount);
        if take > 0 {
            self.kind = Some(e);
            self.amount += take;
        }
        n - take
    }

    /// 倒入谐罐或谐锅，至多 `room` 谐；倒空后瓶子不再限定种类。
    pub fn pour(&mut self, room: u32) -> Option<(Essence, u32)> {
        let kind = self.kind?;
        let n = self.amount.min(room);
        self.amount -= n;
        if self.amount == 0 {
            self.kind = None;
        }
        (n > 0).then_some((kind, n))
    }

    /// 瓶内谐质与数量。
    pub fn content(&self) -> Option<(Essence, u32)> {
        self.kind.map(|k| (k, self.amount))
    }
}

/// 谐锅放不下的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotError {
    /// 谐谱含的种类超过锅能容纳的种类数。
    TooManyKinds,
    /// 某一种谐质超过单种容量。
    Full(Essence),
}

/// 谐锅：无需供电，热源上析出物品谐谱的一半（向下取整）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pot {
    /// 锅内已析出的谐谱。
    pub stored: Spectrum,
}

impl Pot {
    /// 析出一件物品；放不下时整件拒绝，锅内不变。
    pub fn absorb(&mut self, item: &Spectrum) -> Result<(), PotError> {
        let mut half = *item;
        half.div(2);
        let mut next = self.stored;
        next.add(&half, 1);
        if next.kinds() > POT_KINDS {
            return Err(PotError::TooManyKinds);
        }
        if let Some(e) = Essence::ALL.into_iter().find(|&e| next[e] > POT_KIND_CAP) {
            return Err(PotError::Full(e));
        }
        self.stored = next;
        Ok(())
    }
}

/// 谐工作台的额外谐质：够就扣，不够只返回缺项、不扣料。
pub fn take_extra(need: &Spectrum, supply: &mut Spectrum) -> Result<(), Spectrum> {
    let mut miss = Spectrum::default();
    for e in Essence::ALL {
        miss[e] = need[e].saturating_sub(supply[e]);
    }
    if !miss.is_empty() {
        return Err(miss);
    }
    for e in Essence::ALL {
        supply[e] -= need[e];
    }
    Ok(())
}

/// 谐场读数牌显示的内容：当前值、上限与每秒恢复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldReading {
    /// 所在区谐场当前值。
    pub cur: u64,
    /// 上限。
    pub cap: u64,
    /// 每秒恢复。
    pub regen_per_s: u64,
}

/// 读取一个区的谐场读数。
pub fn read_zone(zone: &Zone) -> FieldReading {
    FieldReading {
        cur: zone.cur,
        cap: zone.cap,
        regen_per_s: zone.regen_per_s,
    }
}

/// 谐谱读取仪：查某物品的谐谱，未登记返回 `None`。
pub fn scan(spectra: &BTreeMap<String, Spectrum>, item: &str) -> Option<Spectrum> {
    spectra.get(item).copied()
}
