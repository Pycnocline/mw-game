//! 谐质存储网络：存储元件（1 到 3 级）、过滤器、转换口、供给口与终端的下单预览。
//!
//! 数值只取登记册说明列：元件 1 级 4 种共 1,000 谐，2 级 8 种共 8,000 谐，3 级全部 11 种
//! （四基谐、六合谐、游离谐）共 64,000 谐；供给口每秒最多 20 谐。全部整数，只看游戏毫秒。
//! 预留与交付分开记账：已预留的谐质不能被转换口取走，供给口领走时从库存和预留里一起扣。

use crate::essence::Essence;
use std::collections::{BTreeMap, BTreeSet};

/// 供给口每秒上限（谐）。
pub const SUPPLY_PER_S: u32 = 20;

/// 网络里的谐质种类：十种成分加游离谐。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// 四基谐或六合谐。
    Ess(Essence),
    /// 游离谐。
    Free,
}

/// 各种谐质的数量。
pub type Amounts = BTreeMap<Kind, u32>;

/// 元件档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellTier {
    /// 1 级：4 种、共 1,000 谐。
    T1,
    /// 2 级：8 种、共 8,000 谐（提议）。
    T2,
    /// 3 级：11 种、共 64,000 谐（提议）。
    T3,
}

impl CellTier {
    /// 最多容纳的种类数。
    pub fn max_kinds(self) -> usize {
        match self {
            CellTier::T1 => 4,
            CellTier::T2 => 8,
            CellTier::T3 => 11,
        }
    }

    /// 总容量（谐）。
    pub fn capacity(self) -> u32 {
        match self {
            CellTier::T1 => 1_000,
            CellTier::T2 => 8_000,
            CellTier::T3 => 64_000,
        }
    }
}

/// 一个存储元件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    tier: CellTier,
    held: Amounts,
}

impl Cell {
    /// 空元件。
    pub fn new(tier: CellTier) -> Cell {
        Cell {
            tier,
            held: Amounts::new(),
        }
    }

    /// 元件档位（只读）。
    pub fn tier(&self) -> CellTier {
        self.tier
    }

    /// 全部存量（只读，供宿主存档）。
    pub fn amounts(&self) -> &Amounts {
        &self.held
    }

    /// 从存档重建：档位加存量。存量超出容量或种类数时返回 `None`。
    pub fn restore(tier: CellTier, held: Amounts) -> Option<Cell> {
        let total: u64 = held.values().map(|&n| u64::from(n)).sum();
        let ok = held.len() <= tier.max_kinds()
            && total <= u64::from(tier.capacity())
            && held.values().all(|&n| n > 0);
        ok.then_some(Cell { tier, held })
    }

    /// 某种谐质的存量。
    pub fn amount(&self, k: Kind) -> u32 {
        self.held.get(&k).copied().unwrap_or(0)
    }

    /// 总存量。
    pub fn total(&self) -> u32 {
        self.held.values().sum()
    }

    /// 存入，返回实际存入量；新种类超过种类数上限时不收，总量不超过容量。
    pub fn deposit(&mut self, k: Kind, n: u32) -> u32 {
        if !self.held.contains_key(&k) && self.held.len() >= self.tier.max_kinds() {
            return 0;
        }
        let take = n.min(self.tier.capacity() - self.total());
        if take > 0 {
            *self.held.entry(k).or_insert(0) += take;
        }
        take
    }

    fn take(&mut self, k: Kind, n: u32) -> u32 {
        let got = n.min(self.amount(k));
        if got > 0 {
            *self.held.get_mut(&k).unwrap() -= got;
            if self.amount(k) == 0 {
                self.held.remove(&k);
            }
        }
        got
    }
}

/// 谐质过滤器：只放行白名单内的种类（提议）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    allow: BTreeSet<Kind>,
}

impl Filter {
    /// 按白名单建过滤器。
    pub fn new(allow: &[Kind]) -> Filter {
        Filter {
            allow: allow.iter().copied().collect(),
        }
    }

    /// 是否放行。
    pub fn passes(&self, k: Kind) -> bool {
        self.allow.contains(&k)
    }
}

/// 谐质存储网络：若干元件加按批次的预留。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Network {
    cells: Vec<Cell>,
    reserved: BTreeMap<u32, Amounts>,
}

impl Network {
    /// 用一组元件建网络。
    pub fn new(cells: Vec<Cell>) -> Network {
        Network {
            cells,
            reserved: BTreeMap::new(),
        }
    }

    /// 全部元件（只读，供宿主存档）。
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// 按批次号的预留清单（只读，供宿主存档）。
    pub fn reservations(&self) -> &BTreeMap<u32, Amounts> {
        &self.reserved
    }

    /// 从存档重建元件与预留。某批预留超过自由存量时返回 `None`（存档损坏）。
    pub fn restore(cells: Vec<Cell>, reserved: BTreeMap<u32, Amounts>) -> Option<Network> {
        let net = Network { cells, reserved };
        let mut all = Amounts::new();
        for list in net.reserved.values() {
            for (&k, &n) in list {
                *all.entry(k).or_insert(0) += n;
            }
        }
        all.iter().all(|(&k, &n)| n <= net.stock(k)).then_some(net)
    }

    /// 某种谐质的总存量（含已预留）。
    pub fn stock(&self, k: Kind) -> u32 {
        self.cells.iter().map(|c| c.amount(k)).sum()
    }

    /// 已被预留的量。
    pub fn reserved(&self, k: Kind) -> u32 {
        self.reserved
            .values()
            .map(|m| m.get(&k).copied().unwrap_or(0))
            .sum()
    }

    /// 可自由取用的量：存量减预留。
    pub fn available(&self, k: Kind) -> u32 {
        self.stock(k) - self.reserved(k)
    }

    /// 存入网络，先填已有该种类的元件再填其他，返回实际存入量。
    pub fn insert(&mut self, k: Kind, n: u32) -> u32 {
        let mut left = n;
        for pass in 0..2 {
            for c in &mut self.cells {
                if (c.amount(k) > 0) == (pass == 0) {
                    left -= c.deposit(k, left);
                }
            }
        }
        n - left
    }

    /// 取出最多 `n` 个自由谐质（不动预留），返回实际取出量。
    pub fn withdraw(&mut self, k: Kind, n: u32) -> u32 {
        self.pull(k, n.min(self.available(k)))
    }

    fn pull(&mut self, k: Kind, n: u32) -> u32 {
        let mut left = n;
        for c in &mut self.cells {
            left -= c.take(k, left);
        }
        n - left
    }

    /// 终端预览：按清单算缺口（只算自由量），不改网络。
    pub fn shortfall(&self, need: &Amounts) -> Amounts {
        need.iter()
            .filter_map(|(&k, &n)| {
                let miss = n.saturating_sub(self.available(k));
                (miss > 0).then_some((k, miss))
            })
            .collect()
    }

    /// 终端下单：整批预留，缺口不空则整单失败并返回缺口。批次号已存在也失败（缺口为空表示重号）。
    pub fn order(&mut self, batch: u32, need: &Amounts) -> Result<(), Amounts> {
        let miss = self.shortfall(need);
        if !miss.is_empty() || self.reserved.contains_key(&batch) {
            return Err(miss);
        }
        self.reserved.insert(batch, need.clone());
        Ok(())
    }
}

/// 转换口：把谐罐里的谐质吸入网络，返回吸入量并从罐里扣掉。
pub fn tank_to_network(net: &mut Network, k: Kind, tank: &mut u32) -> u32 {
    let moved = net.insert(k, *tank);
    *tank -= moved;
    moved
}

/// 转换口：从网络放出最多 `room` 个自由谐质到谐罐，返回放出量。
pub fn network_to_tank(net: &mut Network, k: Kind, room: u32) -> u32 {
    net.withdraw(k, room)
}

/// 供给口：按批次清单领取已预留谐质，每秒最多 20 谐，零头留到下次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SupplyPort {
    carry_milli: u32,
}

impl SupplyPort {
    /// 经过 `dt_ms` 毫秒，为 `batch` 领取预留谐质（按种类顺序），返回领到的量。
    /// 领走的量同时从库存和预留里扣掉；批次领完后清单作废，零头清零。
    pub fn claim(&mut self, net: &mut Network, batch: u32, dt_ms: u32) -> Amounts {
        let mut out = Amounts::new();
        let Some(mut list) = net.reserved.remove(&batch) else {
            self.carry_milli = 0;
            return out;
        };
        let budget = self.carry_milli + dt_ms * SUPPLY_PER_S;
        let mut left = budget / 1000;
        let spent = left;
        for (k, n) in list.iter_mut() {
            let got = net.pull(*k, (*n).min(left));
            *n -= got;
            left -= got;
            if got > 0 {
                out.insert(*k, got);
            }
        }
        list.retain(|_, n| *n > 0);
        let used = spent - left;
        if list.is_empty() {
            self.carry_milli = 0;
        } else {
            self.carry_milli = (budget - used * 1000).min(999);
            net.reserved.insert(batch, list);
        }
        out
    }
}
