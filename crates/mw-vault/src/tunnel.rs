//! 隧道：一个入口、1 至 8 个出口，只传一种介质。额度按游戏时间从零起每 1,000 毫秒一个窗口。

use std::collections::BTreeMap;

use crate::Cell;

pub type TunnelId = u32;
pub type EndpointId = u32;

pub const MAX_OUTPUTS: usize = 8;
pub const WINDOW_MS: u64 = 1_000;
/// 物品与流体隧道每个出口每窗口最多转发的量。
pub const ITEMS_PER_WINDOW: u64 = 32;
pub const FLUID_ML_PER_WINDOW: u64 = 4_000;
/// 通道隧道内的全部出口共用的通道数。
pub const CHANNEL_CAP: u32 = 24;
/// 每个端点每秒的待机损耗，能量隧道专用。
pub const STANDBY: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Channel,
    Item,
    Fluid,
    Power,
    Signal,
    Light,
}

impl Kind {
    /// 每出口每窗口的限额，只有物品与流体隧道限速。
    pub fn window_cap(self) -> Option<u64> {
        match self {
            Kind::Item => Some(ITEMS_PER_WINDOW),
            Kind::Fluid => Some(FLUID_ML_PER_WINDOW),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub endpoint: Option<EndpointId>,
    /// 最近一次的坐标。端点被拆后名册保留空位，放回原坐标可以恢复。
    pub at: Option<Cell>,
}

#[derive(Clone, Debug)]
pub struct Tunnel {
    pub id: TunnelId,
    pub name: String,
    pub kind: Kind,
    pub input: EndpointId,
    pub input_at: Cell,
    pub outputs: Vec<Slot>,
    /// 轮询指针：下一个先试的出口。随存档保存。
    pub pointer: usize,
}

/// 额度账本：键 -> (窗口序号, 已用量)。名册按隧道与出口位记一份，端点自己也记一份。
#[derive(Clone, Debug, Default)]
pub struct Quota {
    used: BTreeMap<(u8, u32, u32), (u64, u64)>,
}

impl Quota {
    pub fn window(now: u64) -> u64 {
        now / WINDOW_MS
    }

    fn key(slot_of: Option<(TunnelId, usize)>, endpoint: EndpointId) -> (u8, u32, u32) {
        match slot_of {
            Some((t, s)) => (0, t, s as u32),
            None => (1, endpoint, 0),
        }
    }

    pub fn left(&self, k: (u8, u32, u32), now: u64, cap: u64) -> u64 {
        match self.used.get(&k) {
            Some(&(w, n)) if w == Self::window(now) => cap.saturating_sub(n),
            _ => cap,
        }
    }

    pub fn spend(&mut self, k: (u8, u32, u32), now: u64, n: u64) {
        let w = Self::window(now);
        let e = self.used.entry(k).or_insert((w, 0));
        if e.0 != w {
            *e = (w, 0);
        }
        e.1 += n;
    }

    pub fn slot_key(t: TunnelId, slot: usize) -> (u8, u32, u32) {
        Self::key(Some((t, slot)), 0)
    }

    pub fn endpoint_key(e: EndpointId) -> (u8, u32, u32) {
        Self::key(None, e)
    }
}

/// 通道隧道：出口共用 24 条通道，不能按出口数相乘。按出口顺序给，返回每个出口实际能挂的设备数。
pub fn channel_split(demands: &[u32]) -> Vec<u32> {
    let mut left = CHANNEL_CAP;
    demands
        .iter()
        .map(|&d| {
            let give = d.min(left);
            left -= give;
            give
        })
        .collect()
}

/// 能量隧道：多个出口合计转发量不得超过该次实际输入。按出口顺序给，每个出口不超过它要的量。
pub fn split_power(received: u64, wants: &[u64]) -> Vec<u64> {
    let mut left = received;
    wants
        .iter()
        .map(|&w| {
            let give = w.min(left);
            left -= give;
            give
        })
        .collect()
}
