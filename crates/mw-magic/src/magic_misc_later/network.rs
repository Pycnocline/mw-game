//! 谐合金、二级发电机、谐罐标签与同频谐罐、谐质镜、读数口、调谐件、复制模板与同频共享库存。

use super::gear::POUCH_SLOTS;
use super::gear_bags::Pouch;
use crate::bridge::ENERGY_PER_HEAT;
use crate::essence::{Essence, Spectrum};
use crate::field::Zone;
use crate::infusion::{stability, Infusion, Stability, MAX_SIDE};
use crate::magic_essence_network_storage::{Amounts, Kind};
use crate::magic_misc::{comparator, replicate_cost};
use std::collections::{BTreeMap, BTreeSet};

/// 谐合金锭注谐要求的稳定度。
pub const ALLOY_STABILITY: i32 = 60;
/// 谐合金锭清单里韧的量。
pub const ALLOY_TOUGH: u32 = 12;
/// 谐合金锭清单里铸的量。
pub const ALLOY_CAST: u32 = 12;
/// 一块谐合金块的锭数。
pub const ALLOY_BLOCK_INGOTS: u32 = 9;
/// 一匹谐金布需要的谐金线卷数。
pub const CLOTH_THREADS: u32 = 6;
/// 二级发电机每秒至多烧的炽。
pub const GEN2_MAX_HEAT_PER_S: u64 = 6;
/// 同频谐罐每组至多的罐数。
pub const LINKED_TANKS: usize = 4;
/// 同频谐罐总容量。
pub const LINKED_CAP: u32 = 256;
/// 谐质镜的最大间距（格）。
pub const MIRROR_RANGE: u32 = 32;
/// 谐质镜每秒传输量。
pub const MIRROR_PER_S: u32 = 10;

/// 谐合金锭的注谐清单：韧 12、铸 12。
pub fn alloy_need() -> Spectrum {
    Spectrum::new(&[(Essence::Tough, ALLOY_TOUGH), (Essence::Cast, ALLOY_CAST)])
}

/// 开始一次谐合金锭注谐：稳定度要求 60，不够返回缺口、不创建进度。
pub fn start_alloy(side: &[Option<&str>; MAX_SIDE]) -> Result<Infusion, Stability> {
    let st = stability(side, ALLOY_STABILITY);
    if st.ok() {
        Ok(Infusion::new(alloy_need()))
    } else {
        Err(st)
    }
}

/// 9 个锭压成 1 块：返回（块数，剩余锭数）。
pub fn compress_alloy(ingots: u32) -> (u32, u32) {
    (ingots / ALLOY_BLOCK_INGOTS, ingots % ALLOY_BLOCK_INGOTS)
}

/// 谐合金块拆回锭数。
pub fn uncompress_alloy(blocks: u32) -> u32 {
    blocks * ALLOY_BLOCK_INGOTS
}

/// 6 卷谐金线织成 1 匹：返回（匹数，剩余卷数）。
pub fn weave_cloth(threads: u32) -> (u32, u32) {
    (threads / CLOTH_THREADS, threads % CLOTH_THREADS)
}

/// 二级谐能发电机：仍只烧炽、每谐 4 能量，吞吐提高到每秒至多 6 谐，总能量比不变。
/// 能量以毫单位计，长步短步总量一致。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Generator2 {
    /// 罐里等待燃烧的炽。
    pub heat: u64,
    reserve: u64,
}

impl Generator2 {
    /// 罐里已有 `heat` 份炽的发电机。
    pub fn with_heat(heat: u64) -> Self {
        Self { heat, reserve: 0 }
    }

    /// 最大输出（能量每秒）。
    pub fn max_output() -> u64 {
        GEN2_MAX_HEAT_PER_S * ENERGY_PER_HEAT
    }

    /// 取 `power` 能量每秒、`dt_ms` 毫秒，返回实际给出的毫单位能量。
    pub fn draw(&mut self, power: u64, dt_ms: u64) -> u64 {
        let unit = ENERGY_PER_HEAT * 1000;
        let want = power.min(Self::max_output()) * dt_ms;
        let got = want.min(self.reserve + self.heat * unit);
        let mut need = got.saturating_sub(self.reserve);
        self.reserve -= got - need;
        while need > 0 {
            self.heat -= 1;
            let use_now = need.min(unit);
            self.reserve = unit - use_now;
            need -= use_now;
        }
        got
    }
}

/// 带标签的谐罐：贴标签后只收一种谐质，清空后可更换。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabeledTank {
    label: Option<Kind>,
    held: u32,
}

impl LabeledTank {
    /// 贴标签；罐里还有谐质或已有标签时拒绝（需先清空并撕下）。
    pub fn label(&mut self, k: Kind) -> bool {
        let ok = self.held == 0 && self.label.is_none();
        if ok {
            self.label = Some(k);
        }
        ok
    }

    /// 撕下标签；只有罐空时才行。
    pub fn peel(&mut self) -> bool {
        let ok = self.held == 0;
        if ok {
            self.label = None;
        }
        ok
    }

    /// 灌入谐质：有标签时只收同种，返回实际灌入量。未贴标签的罐不在本规则内，按调用方的罐处理。
    pub fn fill(&mut self, k: Kind, n: u32, cap: u32) -> u32 {
        if self.label.is_some_and(|l| l != k) {
            return 0;
        }
        let add = n.min(cap - self.held);
        self.held += add;
        add
    }
}

/// 同频谐罐组：同区同频码至多 4 罐共享库存，总容量 256 谐。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkedTanks {
    members: BTreeSet<u32>,
    stock: Amounts,
}

impl LinkedTanks {
    /// 加入一罐；已满 4 罐返回 `false`。
    pub fn join(&mut self, tank_id: u32) -> bool {
        if self.members.len() >= LINKED_TANKS && !self.members.contains(&tank_id) {
            return false;
        }
        self.members.insert(tank_id);
        true
    }

    /// 共享库存总量。
    pub fn total(&self) -> u32 {
        self.stock.values().sum()
    }

    /// 灌入，总量不超过 256，返回实际灌入量。
    pub fn fill(&mut self, k: Kind, n: u32) -> u32 {
        let add = n.min(LINKED_CAP - self.total());
        if add > 0 {
            *self.stock.entry(k).or_insert(0) += add;
        }
        add
    }

    /// 取出，返回实际取出量。
    pub fn take(&mut self, k: Kind, n: u32) -> u32 {
        let have = self.stock.get(&k).copied().unwrap_or(0);
        let got = n.min(have);
        if got > 0 {
            self.stock.insert(k, have - got);
        }
        got
    }
}

/// 一对谐质镜是否成段：同区且间距不超过 32 格；成段后视作一段谐质管道。
pub fn mirrors_link(same_zone: bool, dist: u32) -> bool {
    same_zone && dist <= MIRROR_RANGE
}

/// 谐质镜一段的传输量：每秒 10 谐，零头由调用方的毫秒累计（`dt_ms × 10 ÷ 1000` 向下取整）。
pub fn mirror_moved(dt_ms: u32, want: u32) -> u32 {
    let cap = (u64::from(dt_ms) * u64::from(MIRROR_PER_S) / 1000) as u32;
    want.min(cap)
}

/// 中继读数口：绑定设备某面，输出其内部库存占比的 0-15 信号。
pub fn reader_signal(used: u64, capacity: u64) -> u32 {
    comparator(used, capacity)
}

/// 谐场核调谐件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tuner {
    /// 容量调谐：上限 +800、恢复 +1。
    Capacity,
    /// 恢复调谐：上限 +200、恢复 +6。
    Regen,
}

/// 装了调谐件的一个核：在基础值上改为调谐件的加成，替换核原有的 +500、+3。
pub fn tuned_zone(base_cap: u64, base_regen: u64, tuner: Tuner) -> Zone {
    let (c, r) = match tuner {
        Tuner::Capacity => (800, 1),
        Tuner::Regen => (200, 6),
    };
    Zone::new(base_cap + c, base_regen + r)
}

/// 复制模板卡：写入一种目标物品，复制舱按模板取料，免去手工放样本，仍耗 2 倍谐谱。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// 目标物品标识。
    pub target: String,
}

impl Template {
    /// 复制一件目标所耗谐谱：目标谐谱的 2 倍。
    pub fn cost(&self, target_spectrum: &Spectrum) -> Spectrum {
        replicate_cost(target_spectrum)
    }
}

/// 同频码共享库存：频码共享箱与同频背包共用同一份 27 格。
#[derive(Clone, Debug, Default)]
pub struct SharedChests {
    chests: BTreeMap<u32, Pouch>,
}

impl SharedChests {
    /// 取某频码的库存；没有就建空的（27 格）。
    pub fn open(&mut self, code: u32) -> &mut Pouch {
        debug_assert_eq!(POUCH_SLOTS, 27);
        self.chests.entry(code).or_default()
    }
}
