//! 终局组件后期组：物料胶囊、星痕结晶、并行单元与样本盒的规则（#632，首版之后）。
//!
//! 胶囊、结晶与并行单元的数值都来自“提议”，分片里标 `provisional`。全部整数运算，
//! 不读时钟；并行单元只读解析炉的公开状态，不改解析炉。数据在分片 `endgame-cls-component-later`。

use crate::resolver::{Resolver, Rings};
use crate::Key;
use std::collections::BTreeMap;

/// 一件胶囊最多装的物品种类数。
pub const MAX_KINDS: usize = 32;
/// 解析炉最多加装的并行单元数。
pub const MAX_UNITS: u32 = 4;
/// 每个并行单元增加的功率，每秒单位数：与压缩环每级相同。
pub const UNIT_POWER_PER_S: u64 = 1_000;

/// 胶囊的总量上限：t5 为 4,096，t6 为 16,384，t7 为 65,536；其他档位没有胶囊。
pub fn capsule_cap(tier: u8) -> Option<u32> {
    match tier {
        5 => Some(4_096),
        6 => Some(16_384),
        7 => Some(65_536),
        _ => None,
    }
}

/// 装入胶囊失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsuleError {
    /// 已有 32 种，不能再装新种类。
    TooManyKinds,
    /// 总量已满。
    Full,
}

/// 物料胶囊：只装固体物品，按装入顺序保存清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    cap: u32,
    items: Vec<(Key, u32)>,
}

impl Capsule {
    /// 新建空胶囊，档位不是 5 到 7 时返回 `None`。
    pub fn new(tier: u8) -> Option<Self> {
        capsule_cap(tier).map(|cap| Self {
            cap,
            items: Vec::new(),
        })
    }

    /// 当前总件数。
    pub fn total(&self) -> u32 {
        self.items.iter().map(|&(_, n)| n).sum()
    }

    /// 内容清单（按住查看）：物品与件数，按首次装入的顺序。
    pub fn contents(&self) -> &[(Key, u32)] {
        &self.items
    }

    /// 装入 `n` 件，返回实际装入的件数（总量不足时只装一部分）。
    pub fn insert(&mut self, key: Key, n: u32) -> Result<u32, CapsuleError> {
        let slot = self.items.iter().position(|&(k, _)| k == key);
        if slot.is_none() && self.items.len() >= MAX_KINDS {
            return Err(CapsuleError::TooManyKinds);
        }
        let room = self.cap - self.total();
        if room == 0 {
            return Err(CapsuleError::Full);
        }
        let put = n.min(room);
        match slot {
            Some(i) => self.items[i].1 += put,
            None => self.items.push((key, put)),
        }
        Ok(put)
    }

    /// 取出至多 `n` 件，返回实际取出数；取空的种类从清单移除。
    pub fn take(&mut self, key: Key, n: u32) -> u32 {
        let Some(i) = self.items.iter().position(|&(k, _)| k == key) else {
            return 0;
        };
        let got = n.min(self.items[i].1);
        self.items[i].1 -= got;
        if self.items[i].1 == 0 {
            self.items.remove(i);
        }
        got
    }
}

/// 星痕结晶兑换失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeError {
    /// “星痕外送”节点尚未开放。
    NotLicensed,
    /// 兑换不可逆，需要先二次确认。
    NeedConfirm,
    /// 可用星痕点不足，缺几点。
    NeedPoints { missing: u64 },
}

/// 星痕结晶的持有数。只有兑换和消耗，没有换回星痕点的途径。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Crystals {
    held: u64,
}

impl Crystals {
    /// 已持有的枚数。
    pub fn held(&self) -> u64 {
        self.held
    }

    /// 把 `n` 点星痕兑换成 `n` 枚结晶，从 `points` 扣点。失败时都不改变。
    pub fn exchange(
        &mut self,
        licensed: bool,
        confirmed: bool,
        points: &mut u64,
        n: u64,
    ) -> Result<(), ExchangeError> {
        if !licensed {
            return Err(ExchangeError::NotLicensed);
        }
        if !confirmed {
            return Err(ExchangeError::NeedConfirm);
        }
        if *points < n {
            return Err(ExchangeError::NeedPoints {
                missing: n - *points,
            });
        }
        *points -= n;
        self.held += n;
        Ok(())
    }

    /// 消耗 `n` 枚，不够时什么都不扣并返回 `false`。
    pub fn spend(&mut self, n: u64) -> bool {
        if self.held < n {
            return false;
        }
        self.held -= n;
        true
    }
}

/// 并行单元操作失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitError {
    /// 已加装满 4 个。
    AtMax,
    /// 炉在工作，不可取回。
    Working,
    /// 没有可取回的单元。
    None,
}

/// 解析炉上加装的并行单元。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Parallel {
    units: u32,
}

impl Parallel {
    /// 已加装的个数。
    pub fn units(&self) -> u32 {
        self.units
    }

    /// 加装 1 个。
    pub fn install(&mut self) -> Result<(), UnitError> {
        if self.units >= MAX_UNITS {
            return Err(UnitError::AtMax);
        }
        self.units += 1;
        Ok(())
    }

    /// 取回 1 个回物品栏；炉有在制批次时拒绝。
    pub fn remove(&mut self, furnace: &Resolver) -> Result<(), UnitError> {
        if furnace.active().is_some() {
            return Err(UnitError::Working);
        }
        if self.units == 0 {
            return Err(UnitError::None);
        }
        self.units -= 1;
        Ok(())
    }

    /// 同时处理的样本数：压缩环级别加单元数。
    pub fn samples(&self, rings: &Rings) -> u32 {
        rings.compress as u32 + self.units
    }

    /// 运行功率，每秒单位数：环的功率加每个单元 1,000。
    pub fn power_per_s(&self, rings: &Rings) -> u64 {
        rings.power_per_s() + UNIT_POWER_PER_S * self.units as u64
    }

    /// 每批耗能（单位）。
    pub fn batch_energy(&self, rings: &Rings) -> u64 {
        self.power_per_s(rings) * rings.batch_ms() as u64 / 1000
    }
}

/// 区域编号，含义由世界篇区域资源表定义。
pub type Region = u32;

/// 往样本盒放样本失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseError {
    /// 该区域的格子里已是另一个等级的样本。
    TierMismatch { held: u8 },
}

/// 样本盒：每个区域一格，不同区域的样本不混放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SampleCase {
    slots: BTreeMap<Region, (u8, u32)>,
}

impl SampleCase {
    /// 往某区域的格子放 `n` 份等级为 `tier` 的样本。
    pub fn add(&mut self, region: Region, tier: u8, n: u32) -> Result<(), CaseError> {
        let slot = self.slots.entry(region).or_insert((tier, 0));
        if slot.0 != tier {
            return Err(CaseError::TierMismatch { held: slot.0 });
        }
        slot.1 += n;
        Ok(())
    }

    /// 从某区域的格子取至多 `n` 份，返回实际取出数；取空的格子移除。
    pub fn take(&mut self, region: Region, n: u32) -> u32 {
        let Some(slot) = self.slots.get_mut(&region) else {
            return 0;
        };
        let got = n.min(slot.1);
        slot.1 -= got;
        if slot.1 == 0 {
            self.slots.remove(&region);
        }
        got
    }

    /// 某区域格子里的样本份数。
    pub fn count(&self, region: Region) -> u32 {
        self.slots.get(&region).map_or(0, |s| s.1)
    }

    /// 有样本的区域，按编号升序。
    pub fn regions(&self) -> Vec<Region> {
        self.slots.keys().copied().collect()
    }
}
