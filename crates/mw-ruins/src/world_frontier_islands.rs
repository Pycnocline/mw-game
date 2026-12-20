//! 浮礁带内容组（world-frontier-islands）：能量簇的储能与汲取、读数仪的预计时间，
//! 以及浮礁主题到能量簇、矿物方块标识的对应。全程整数，时间单位为游戏秒。
use crate::{IslandPlan, Theme};

/// 一座能量簇：容量 C、每秒恢复速率 r 与当前储能。永不损坏，储能为 0 时仍按 r 恢复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cluster {
    /// 容量 C。
    pub capacity: u64,
    /// 每秒恢复速率 r。
    pub recover: u64,
    /// 当前储能，始终不超过容量。
    pub stored: u64,
}

impl Cluster {
    /// 新建一座满储能的能量簇。
    pub fn full(capacity: u64, recover: u64) -> Self {
        Self {
            capacity,
            recover,
            stored: capacity,
        }
    }

    /// 汲取速率 p 能否无限持续（p ≤ r）。
    pub fn sustainable(&self, p: u64) -> bool {
        p <= self.recover
    }

    /// 推进 1 秒，汲能器请求速率 p，返回这一秒向电网输出的量。
    /// 可用量为储能加恢复量，输出取 p 与可用量的较小者，余量封顶于容量。
    pub fn step(&mut self, p: u64) -> u64 {
        let avail = self.stored.saturating_add(self.recover);
        let out = p.min(avail);
        self.stored = (avail - out).min(self.capacity);
        out
    }

    /// 以恒定速率 p 推进 `secs` 秒，返回累计输出。逐秒推进，因此分段推进与一次推进结果相同。
    pub fn advance(&mut self, p: u64, secs: u64) -> u64 {
        (0..secs).fold(0u64, |sum, _| sum.saturating_add(self.step(p)))
    }

    /// 簇读数仪：以速率 p 持续汲取，还要多少秒储能降到 0、输出降为 r。
    /// p ≤ r 时永远不会降低，返回 `None`；否则向上取整。
    pub fn secs_until_floor(&self, p: u64) -> Option<u64> {
        let net = p.checked_sub(self.recover).filter(|n| *n > 0)?;
        Some(self.stored.div_ceil(net))
    }

    /// 汲能器停用后，储能回满还要多少秒；已满返回 0，r 为 0 且未满返回 `None`。
    pub fn secs_to_full(&self) -> Option<u64> {
        let gap = self.capacity.saturating_sub(self.stored);
        if gap == 0 {
            return Some(0);
        }
        (self.recover > 0).then(|| gap.div_ceil(self.recover))
    }
}

/// 浮礁主题对应的能量簇方块标识。
pub fn cluster_id(theme: Theme) -> &'static str {
    match theme {
        Theme::Crystal => "base:energy_cluster_crystal",
        Theme::Slag => "base:energy_cluster_slag",
        Theme::Tundra => "base:energy_cluster_tundra",
    }
}

/// 浮礁主题对应的特产矿方块标识；苔原浮礁的特产没有给出，返回 `None`。
pub fn reef_ore_id(theme: Theme) -> Option<&'static str> {
    match theme {
        Theme::Crystal => Some("base:ore_reef_crystal"),
        Theme::Slag => Some("base:ore_reef_slag"),
        Theme::Tundra => None,
    }
}

/// 一座浮礁上能量簇的位置与方块标识，来自布局里的簇坐标与主题。
pub fn cluster_site(plan: &IslandPlan) -> ([i64; 3], &'static str) {
    (plan.cluster, cluster_id(plan.theme))
}
