//! 物料与流量：物料胶囊的打包与拆包、流量闸、储能塔信号口、产物分拣口、防混装储罐、致密核架。

use crate::Key;
use std::collections::BTreeMap;

/// 胶囊最多装的物品种类数。
pub const CAPSULE_KINDS: usize = 32;
/// 胶囊总量上限，按档位 5、6、7（提议）。
pub const CAPSULE_TOTAL: [u32; 3] = [4_096, 16_384, 65_536];
/// 拆包器每秒释放件数。
pub const UNPACK_PER_S: u64 = 64;
/// 红石信号强度上限。
pub const SIGNAL_MAX: u8 = 15;
/// 产物分拣口最多出口数。
pub const MAX_OUTPUTS: usize = 8;

/// 物料胶囊：按装入顺序记种类，总量与种类数有上限。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    total_cap: u32,
    items: Vec<(Key, u32)>,
}

impl Capsule {
    /// 档位 5 到 7 的空胶囊，其他档位返回 `None`。
    pub fn new(tier: u8) -> Option<Self> {
        let total_cap = *CAPSULE_TOTAL.get(tier.checked_sub(5)? as usize)?;
        Some(Self {
            total_cap,
            items: Vec::new(),
        })
    }

    /// 当前总件数。
    pub fn total(&self) -> u32 {
        self.items.iter().map(|i| i.1).sum()
    }

    /// 按装入顺序的内容清单。
    pub fn items(&self) -> &[(Key, u32)] {
        &self.items
    }

    /// 装入 `n` 件，返回实际装入数（受总量与 32 种上限限制）。
    pub fn put(&mut self, item: Key, n: u32) -> u32 {
        let room = self.total_cap - self.total();
        let n = n.min(room);
        if let Some(slot) = self.items.iter_mut().find(|i| i.0 == item) {
            slot.1 += n;
        } else if n > 0 && self.items.len() < CAPSULE_KINDS {
            self.items.push((item, n));
        } else {
            return 0;
        }
        n
    }

    /// 按种类顺序取出至多 `n` 件。
    fn take(&mut self, mut n: u64) -> Vec<(Key, u32)> {
        let mut out = Vec::new();
        for slot in self.items.iter_mut() {
            let k = (slot.1 as u64).min(n) as u32;
            if k > 0 {
                slot.1 -= k;
                n -= k as u64;
                out.push((slot.0, k));
            }
        }
        self.items.retain(|i| i.1 > 0);
        out
    }
}

/// 打包器：默认关闭，开启后按设定顺序把出口缓冲装入胶囊。
#[derive(Clone, Debug, Default)]
pub struct Packer {
    /// 是否开启，默认关闭。
    pub enabled: bool,
    /// 装入顺序。
    pub order: Vec<Key>,
}

impl Packer {
    /// 把缓冲里按 `order` 排列的物品装入胶囊，缓冲相应减少；关闭时什么都不做。返回装入总数。
    pub fn pack(&self, buffer: &mut Vec<(Key, u32)>, capsule: &mut Capsule) -> u32 {
        if !self.enabled {
            return 0;
        }
        let mut done = 0;
        for key in &self.order {
            for slot in buffer.iter_mut().filter(|s| s.0 == *key) {
                let n = capsule.put(slot.0, slot.1);
                slot.1 -= n;
                done += n;
            }
        }
        buffer.retain(|s| s.1 > 0);
        done
    }
}

/// 拆包器：每秒 64 件，按种类顺序释放，毫秒累加不丢零头。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unpacker {
    acc: u64,
}

impl Unpacker {
    /// 推进 `dt_ms` 毫秒，返回释放的物品，以及胶囊是否已空（空了自动回收）。
    pub fn release(&mut self, capsule: &mut Capsule, dt_ms: u64) -> (Vec<(Key, u32)>, bool) {
        self.acc += dt_ms * UNPACK_PER_S;
        let want = self.acc / 1000;
        let out = capsule.take(want);
        let freed: u64 = out.iter().map(|i| i.1 as u64).sum();
        self.acc -= freed * 1000;
        if freed < want {
            // 胶囊已空：用不上的整件额度作废，只留不足一件的零头。
            self.acc %= 1000;
        }
        (out, capsule.items.is_empty())
    }
}

/// 流量闸：按信号强度线性限定每秒通过量，信号 0 全关、15 全开；超过 15 按 15。
/// 能量闸与流体闸同一规则。
pub fn gate_limit(max_per_s: u64, signal: u8) -> u64 {
    max_per_s * signal.min(SIGNAL_MAX) as u64 / SIGNAL_MAX as u64
}

/// 实际通过量：请求速率与闸上限的较小者。
pub fn gate_pass(requested_per_s: u64, max_per_s: u64, signal: u8) -> u64 {
    requested_per_s.min(gate_limit(max_per_s, signal))
}

/// 储能塔信号口：按存量占比输出 0 到 15，向下取整，满仓才是 15。
pub fn tower_signal(stored: u64, capacity: u64) -> u8 {
    if capacity == 0 {
        return 0;
    }
    (stored.min(capacity) as u128 * SIGNAL_MAX as u128 / capacity as u128) as u8
}

/// 分拣出口：过滤列表与剩余空间。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// 过滤列表。
    pub filter: Vec<Key>,
    /// 剩余空间，件。
    pub space: u32,
}

/// 整批暂停的原因，指明是哪个出口或哪种产物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 该序号的出口放不下。
    Full { output: usize },
    /// 没有出口接收这种产物。
    Unrouted { item: Key },
}

/// 按过滤列表把一批产物分到各出口（每种产物走第一个收它的出口）。任何一件放不下则整批不动。
pub fn sort_batch(
    outputs: &[Output],
    products: &[(Key, u32)],
) -> Result<Vec<(usize, Key, u32)>, Stall> {
    let mut used = vec![0u32; outputs.len()];
    let mut plan = Vec::new();
    for &(item, n) in products {
        let i = outputs
            .iter()
            .position(|o| o.filter.contains(&item))
            .ok_or(Stall::Unrouted { item })?;
        used[i] += n;
        if used[i] > outputs[i].space {
            return Err(Stall::Full { output: i });
        }
        plan.push((i, item, n));
    }
    Ok(plan)
}

/// 储罐错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TankError {
    /// 罐里已有别的流体，附现存种类。
    Mixed { held: Key },
}

/// 防混装的储罐：空罐才能换流体种类。工质罐、高温工质罐、催化液罐、等离子罐共用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tank {
    cap_ml: u64,
    fluid: Option<Key>,
    amount_ml: u64,
}

impl Tank {
    /// 空罐。
    pub fn new(cap_ml: u64) -> Self {
        Self {
            cap_ml,
            fluid: None,
            amount_ml: 0,
        }
    }

    /// 工质罐：容量不低于一批的工质量（[`crate::resolver::WORKING_FLUID_ML`]，与设计里的 100,000 同数）。
    pub fn for_medium(cap_ml: u64) -> Option<Self> {
        (cap_ml >= crate::resolver::WORKING_FLUID_ML).then(|| Self::new(cap_ml))
    }

    /// 剩余空间，毫升。
    pub fn space_ml(&self) -> u64 {
        self.cap_ml - self.amount_ml
    }

    /// 现存量，毫升。
    pub fn amount_ml(&self) -> u64 {
        self.amount_ml
    }

    /// 灌入，返回实际灌入量；种类与现存不同则拒绝。
    pub fn fill(&mut self, fluid: Key, ml: u64) -> Result<u64, TankError> {
        if let Some(held) = self.fluid.filter(|&h| h != fluid && self.amount_ml > 0) {
            return Err(TankError::Mixed { held });
        }
        let n = ml.min(self.space_ml());
        self.fluid = Some(fluid);
        self.amount_ml += n;
        Ok(n)
    }

    /// 取出至多 `ml`，返回实际取出量；取空后罐可换种类。
    pub fn take(&mut self, ml: u64) -> u64 {
        let n = ml.min(self.amount_ml);
        self.amount_ml -= n;
        n
    }
}

/// 致密核架：存放致密核，原初合金订单从架上预留，取回即放入物品栏。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelf {
    cores: BTreeMap<Key, (u32, u32)>,
}

impl Shelf {
    /// 放一颗致密核。
    pub fn deposit(&mut self, key: Key) {
        self.cores.entry(key).or_default().0 += 1;
    }

    /// 订单预留一颗，没有空闲的返回 `false`。
    pub fn reserve(&mut self, key: Key) -> bool {
        match self.cores.get_mut(&key) {
            Some(c) if c.0 > c.1 => {
                c.1 += 1;
                true
            }
            _ => false,
        }
    }

    /// 取回一颗未预留的，放入物品栏。
    pub fn withdraw(&mut self, key: Key) -> bool {
        match self.cores.get_mut(&key) {
            Some(c) if c.0 > c.1 => {
                c.0 -= 1;
                true
            }
            _ => false,
        }
    }

    /// 架上总数与已预留数。
    pub fn counts(&self, key: Key) -> (u32, u32) {
        self.cores.get(&key).copied().unwrap_or_default()
    }
}
