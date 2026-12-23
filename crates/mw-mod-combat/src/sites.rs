//! 地面设施的持久状态：尖桩、路障、炮台护墙、警报器，以及敌人身上的定身与减速。
//! 数值全部来自 `mw_combat` 规则常量；位置是整格，时间是游戏毫秒。
use mw_combat::tools_base_turrets_later::{Creature, Durable, Siren};
use mw_runtime::Coord;
use mw_runtime::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

/// 一只敌人身上的移动限制。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// 定身到何时（毫秒，不含）。
    pub root_until_ms: u64,
    /// 减速百分比，0 至 100。
    pub slow_percent: u32,
    /// 减速到何时（毫秒，不含）。
    pub slow_until_ms: u64,
}

/// 设施与敌人状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sites {
    /// 尖桩位置。
    pub spikes: BTreeSet<[Coord; 3]>,
    /// 路障耐久。
    pub barricades: BTreeMap<[Coord; 3], Durable>,
    /// 炮台护墙耐久。
    pub walls: BTreeMap<[Coord; 3], Durable>,
    /// 警报器及其是否收到信号。
    pub sirens: BTreeMap<[Coord; 3], bool>,
    /// 敌人编号到移动限制。
    pub status: BTreeMap<u64, Status>,
}

impl Sites {
    /// 没有任何设施（不含敌人状态）。
    pub fn is_empty(&self) -> bool {
        self.spikes.is_empty()
            && self.barricades.is_empty()
            && self.walls.is_empty()
            && self.sirens.is_empty()
    }
    /// 有会在整秒结算时动作的设施。
    pub fn armed(&self) -> bool {
        !self.spikes.is_empty()
    }
    /// 该格上的路障或护墙，可受损与修复。
    pub fn durable_at(&mut self, p: [Coord; 3]) -> Option<&mut Durable> {
        match self.barricades.get_mut(&p) {
            Some(d) => Some(d),
            None => self.walls.get_mut(&p),
        }
    }
    /// 该格是否有路障或护墙。
    pub fn has_durable(&self, p: [Coord; 3]) -> bool {
        self.barricades.contains_key(&p) || self.walls.contains_key(&p)
    }
    /// 是否被定身。
    pub fn rooted(&self, id: u64, now_ms: u64) -> bool {
        self.status
            .get(&id)
            .is_some_and(|s| now_ms < s.root_until_ms)
    }
    /// 移动速度百分比：减速期内为 100 减减速值，否则 100。
    pub fn speed_percent(&self, id: u64, now_ms: u64) -> u32 {
        match self.status.get(&id) {
            Some(s) if now_ms < s.slow_until_ms => 100 - s.slow_percent.min(100),
            _ => 100,
        }
    }
    /// 记录定身，已有更晚的结束时刻时保留更晚者。
    pub fn root(&mut self, id: u64, now_ms: u64, ms: u64) {
        let s = self.status.entry(id).or_default();
        s.root_until_ms = s.root_until_ms.max(now_ms.saturating_add(ms));
    }
    /// 记录减速，取较强者；结束时刻取较晚者。
    pub fn slow(&mut self, id: u64, now_ms: u64, percent: u32, ms: u64) {
        let s = self.status.entry(id).or_default();
        let live = now_ms < s.slow_until_ms;
        s.slow_percent = if live {
            s.slow_percent.max(percent)
        } else {
            percent
        };
        s.slow_until_ms = s.slow_until_ms.max(now_ms.saturating_add(ms));
    }
    /// 丢掉已过期或敌人已不在的状态。
    pub fn prune(&mut self, now_ms: u64, alive: impl Fn(u64) -> bool) {
        self.status
            .retain(|&id, s| alive(id) && (now_ms < s.root_until_ms || now_ms < s.slow_until_ms));
    }
    /// 各警报器应通知的玩家：只有收到信号的警报器出声。
    pub fn alerts(&self, players: &[Creature]) -> Vec<([Coord; 3], Vec<u64>)> {
        self.sirens
            .iter()
            .filter_map(|(&at, &powered)| {
                let ids = Siren { powered }.alerted(at, players);
                (!ids.is_empty()).then_some((at, ids))
            })
            .collect()
    }
}

fn point(r: &mut Reader<'_>) -> Result<[Coord; 3], String> {
    r.coords()
}
fn put(w: &mut Writer, p: [Coord; 3]) {
    w.coords(p);
}
fn durables(w: &mut Writer, m: &BTreeMap<[Coord; 3], Durable>) {
    w.u32(m.len() as u32);
    for (&p, d) in m {
        put(w, p);
        w.u32(d.hp()).u32(d.max_hp());
    }
}
fn read_durables(r: &mut Reader<'_>) -> Result<BTreeMap<[Coord; 3], Durable>, String> {
    let mut m = BTreeMap::new();
    for _ in 0..r.u32()? {
        let p = point(r)?;
        let (hp, max) = (r.u32()?, r.u32()?);
        if hp > max || max == 0 || m.insert(p, Durable::from_parts(hp, max)).is_some() {
            return Err("耐久设施记录非法".into());
        }
    }
    Ok(m)
}

impl Sites {
    pub(super) fn encode(&self, w: &mut Writer) {
        w.u32(self.spikes.len() as u32);
        for &p in &self.spikes {
            put(w, p);
        }
        durables(w, &self.barricades);
        durables(w, &self.walls);
        w.u32(self.sirens.len() as u32);
        for (&p, &on) in &self.sirens {
            put(w, p);
            w.u8(u8::from(on));
        }
        w.u32(self.status.len() as u32);
        for (&id, s) in &self.status {
            w.u64(id)
                .u64(s.root_until_ms)
                .u32(s.slow_percent)
                .u64(s.slow_until_ms);
        }
    }
    pub(super) fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut s = Sites::default();
        for _ in 0..r.u32()? {
            if !s.spikes.insert(point(r)?) {
                return Err("尖桩位置重复".into());
            }
        }
        s.barricades = read_durables(r)?;
        s.walls = read_durables(r)?;
        for _ in 0..r.u32()? {
            let p = point(r)?;
            let on = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("警报器标记非法".into()),
            };
            if s.sirens.insert(p, on).is_some() {
                return Err("警报器位置重复".into());
            }
        }
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let st = Status {
                root_until_ms: r.u64()?,
                slow_percent: r.u32()?,
                slow_until_ms: r.u64()?,
            };
            if st.slow_percent > 100 || s.status.insert(id, st).is_some() {
                return Err("敌人状态非法".into());
            }
        }
        Ok(s)
    }
}
