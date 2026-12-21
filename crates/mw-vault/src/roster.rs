//! 隧道名册：网络的一部分，不依赖任何工具。负责绑定、回路检查、额度归属与统计。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::rings::on_ring;
use crate::tunnel::{EndpointId, Kind, Quota, Slot, Tunnel, TunnelId, MAX_OUTPUTS, STANDBY};
use crate::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelError {
    Unknown,
    /// 出口已满 8 个，或出口位不存在。
    Slot,
    /// 会形成回路，保留旧绑定。
    Loop,
    /// 端点介质与隧道不符。
    Kind,
}

/// 通过量只展示最近这么久，更早的记录在下次转发时丢弃。
const RECENT_MS: u64 = 10_000;

#[derive(Default)]
pub struct Roster {
    tunnels: BTreeMap<TunnelId, Tunnel>,
    quota: Quota,
    /// 隧道 -> 它的出口能到达的其他隧道。
    edges: BTreeMap<TunnelId, BTreeSet<TunnelId>>,
    /// 环内被暂停的隧道，断环后恢复。
    paused: BTreeSet<TunnelId>,
    /// 最近的通过量，按时刻升序，同一时刻合并成一条。
    log: BTreeMap<TunnelId, VecDeque<(u64, u64)>>,
}

impl Roster {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: TunnelId) -> Option<&Tunnel> {
        self.tunnels.get(&id)
    }

    pub fn create(
        &mut self,
        id: TunnelId,
        name: &str,
        kind: Kind,
        input: EndpointId,
        at: Cell,
    ) -> bool {
        if self.tunnels.contains_key(&id) {
            return false;
        }
        let t = Tunnel {
            id,
            name: name.into(),
            kind,
            input,
            input_at: at,
            outputs: Vec::new(),
            pointer: 0,
        };
        self.tunnels.insert(id, t);
        true
    }

    pub fn rename(&mut self, id: TunnelId, name: &str) -> bool {
        self.tunnels
            .get_mut(&id)
            .map(|t| t.name = name.into())
            .is_some()
    }

    /// 某隧道的出口能到达的其他隧道是否会回到自己。
    fn reaches(&self, target: TunnelId, extra: &BTreeSet<TunnelId>) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<TunnelId> = extra.iter().copied().collect();
        while let Some(n) = stack.pop() {
            if n == target {
                return true;
            }
            if seen.insert(n) {
                stack.extend(self.edges.get(&n).into_iter().flatten().copied());
            }
        }
        false
    }

    /// 绑定或改绑一个出口。`downstream` 是该出口接收面能到达的其他隧道入口。
    /// 能从出口回到同一入口就拒绝，保留旧绑定。
    pub fn connect(
        &mut self,
        id: TunnelId,
        slot: usize,
        endpoint: EndpointId,
        at: Cell,
        downstream: &BTreeSet<TunnelId>,
    ) -> Result<(), TunnelError> {
        let t = self.tunnels.get(&id).ok_or(TunnelError::Unknown)?;
        if slot >= MAX_OUTPUTS || slot > t.outputs.len() {
            return Err(TunnelError::Slot);
        }
        if downstream.contains(&id) || self.reaches(id, downstream) {
            return Err(TunnelError::Loop);
        }
        let t = self.tunnels.get_mut(&id).unwrap();
        let new = Slot {
            endpoint: Some(endpoint),
            at: Some(at),
        };
        match t.outputs.get_mut(slot) {
            Some(s) => *s = new,
            None => t.outputs.push(new),
        }
        self.edges
            .entry(id)
            .or_default()
            .extend(downstream.iter().copied());
        Ok(())
    }

    /// 重新给出全部连线关系（接线、改端口、恢复供电、重连或读档后），
    /// 环内的隧道暂停并标出，断环后恢复。返回暂停的隧道。耗时与连线总数成正比。
    pub fn rewire(&mut self, edges: BTreeMap<TunnelId, BTreeSet<TunnelId>>) -> BTreeSet<TunnelId> {
        self.edges = edges;
        self.paused = on_ring(&self.edges);
        self.paused.retain(|t| self.tunnels.contains_key(t));
        self.paused.clone()
    }

    pub fn is_paused(&self, id: TunnelId) -> bool {
        self.paused.contains(&id)
    }

    /// 拆下端点：名册保留空位和坐标，隧道其余出口照常。
    pub fn remove_endpoint(&mut self, endpoint: EndpointId) {
        for t in self.tunnels.values_mut() {
            for s in t
                .outputs
                .iter_mut()
                .filter(|s| s.endpoint == Some(endpoint))
            {
                s.endpoint = None;
            }
        }
    }

    /// 在空位放回端点：坐标必须是原坐标，或由有权限的人手动改绑。
    pub fn restore(
        &mut self,
        id: TunnelId,
        slot: usize,
        endpoint: EndpointId,
        at: Cell,
        manual: bool,
    ) -> bool {
        let Some(s) = self
            .tunnels
            .get_mut(&id)
            .and_then(|t| t.outputs.get_mut(slot))
        else {
            return false;
        };
        if s.endpoint.is_some() || (!manual && s.at != Some(at)) {
            return false;
        }
        *s = Slot {
            endpoint: Some(endpoint),
            at: Some(at),
        };
        true
    }

    /// 世界里高亮的端点坐标。
    pub fn highlight(&self, id: TunnelId) -> Vec<Cell> {
        let Some(t) = self.tunnels.get(&id) else {
            return Vec::new();
        };
        std::iter::once(t.input_at)
            .chain(t.outputs.iter().filter_map(|s| s.at))
            .collect()
    }

    /// 转发。每次只给出口 1 个 `quantum`，按出口编号轮询，跳过放不下或额度用完的出口，
    /// 只在成功转发后推进指针并扣额度。来源扣除由 `accept` 的接收结果决定，没接收的留在来源。
    pub fn forward(
        &mut self,
        id: TunnelId,
        now: u64,
        mut amount: u64,
        quantum: u64,
        accept: &mut dyn FnMut(usize, u64) -> u64,
    ) -> u64 {
        if self.paused.contains(&id) {
            return 0;
        }
        let Some(t) = self.tunnels.get(&id) else {
            return 0;
        };
        let Some(cap) = t.kind.window_cap() else {
            return 0;
        };
        let n = t.outputs.len();
        let mut pointer = t.pointer;
        let mut moved = 0;
        'outer: while amount > 0 && n > 0 {
            for step in 0..n {
                let slot = (pointer + step) % n;
                let Some(ep) = self.tunnels[&id].outputs[slot].endpoint else {
                    continue;
                };
                let (sk, ek) = (Quota::slot_key(id, slot), Quota::endpoint_key(ep));
                let room = self
                    .quota
                    .left(sk, now, cap)
                    .min(self.quota.left(ek, now, cap));
                let want = quantum.min(amount).min(room);
                if want == 0 {
                    continue;
                }
                let got = accept(slot, want).min(want);
                if got == 0 {
                    continue;
                }
                self.quota.spend(sk, now, got);
                self.quota.spend(ek, now, got);
                pointer = (slot + 1) % n;
                amount -= got;
                moved += got;
                continue 'outer;
            }
            break;
        }
        self.tunnels.get_mut(&id).unwrap().pointer = pointer;
        if moved > 0 {
            let log = self.log.entry(id).or_default();
            while log.front().is_some_and(|&(t, _)| t + RECENT_MS <= now) {
                log.pop_front();
            }
            match log.back_mut() {
                Some((t, n)) if *t == now => *n += moved,
                _ => log.push_back((now, moved)),
            }
        }
        moved
    }

    /// 最近 10 秒的通过量，只用于展示。`now` 不早于最近一次转发的时刻。
    pub fn recent(&self, id: TunnelId, now: u64) -> u64 {
        self.log
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|&&(t, _)| t + RECENT_MS > now && t <= now)
            .map(|&(_, n)| n)
            .sum()
    }

    /// 能量隧道的待机损耗：每个在位端点每秒 1 单位，由外层网络供给。
    pub fn standby(&self, id: TunnelId) -> u32 {
        self.tunnels.get(&id).map_or(0, |t| {
            STANDBY * (1 + t.outputs.iter().filter(|s| s.endpoint.is_some()).count() as u32)
        })
    }
}
