//! 世界与采掘 · 露头、探测器与矿根钻机（#759）。
//!
//! 全部为整数运算，只依赖游戏毫秒：钻机产出与推进步长无关，分段推进、
//! 存档恢复和一次推进到底的结果相同。
#![deny(missing_docs)]

use crate::wrr::Weighted;

/// 一级探测器范围（方块）。
pub const RANGE_T1: i64 = 48;
/// 二级探测器范围（方块）。
pub const RANGE_T2: i64 = 96;
/// 三级探测器范围（方块）。
pub const RANGE_T3: i64 = 160;
/// 手持探测仪相当于的探测器等级。
pub const HANDHELD_TIER: u8 = 1;

const OUTCROP_ORES: [&str; 11] = [
    "iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz", "gold", "lead", "silver",
];

/// 主矿对应的露头方块标识。接受 `ore_iron` 或 `base:ore_iron` 写法，未登记的主矿返回 `None`。
pub fn outcrop_id(main_ore: &str) -> Option<String> {
    let name = main_ore.strip_prefix("base:").unwrap_or(main_ore);
    let key = name.strip_prefix("ore_")?;
    OUTCROP_ORES
        .contains(&key)
        .then(|| format!("base:outcrop_{key}"))
}

/// 探测器等级对应的范围（方块）。一至三级之外返回 `None`。
pub fn detector_range(tier: u8) -> Option<i64> {
    match tier {
        1 => Some(RANGE_T1),
        2 => Some(RANGE_T2),
        3 => Some(RANGE_T3),
        _ => None,
    }
}

/// 调用方提供的矿床完整信息；探测器只按等级决定其中哪些可见。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepositInfo {
    /// 矿床中心坐标。
    pub center: [i64; 3],
    /// 主矿名，例如 `ore_iron`。
    pub main: String,
    /// 完整成分（矿名、块数权重），主矿在先。
    pub comp: Vec<(String, u32)>,
    /// 深度带名：`shallow`、`mid` 或 `deep`。
    pub band: String,
    /// 矿体剩余块数。
    pub remaining: u64,
    /// 矿根坐标。
    pub root: [i64; 3],
}

/// 一次探测写入勘测图层的结果；高等级才有的项在低等级为 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 矿床中心坐标，一级起可见。
    pub center: [i64; 3],
    /// 主矿，一级起可见。
    pub main: String,
    /// 完整成分，二级起可见。
    pub comp: Option<Vec<(String, u32)>>,
    /// 深度带，二级起可见。
    pub band: Option<String>,
    /// 矿体剩余块数，三级可见。
    pub remaining: Option<u64>,
    /// 矿根位置，三级可见。
    pub root: Option<[i64; 3]>,
}

/// 水平面（x、z）上的平方距离，向上不会溢出到负值。
fn dist2(a: [i64; 3], b: [i64; 3]) -> i128 {
    let dx = i128::from(a[0] - b[0]);
    let dz = i128::from(a[2] - b[2]);
    dx * dx + dz * dz
}

/// 以 `origin` 为中心按等级探测，返回范围内（含边界）的矿床读数，由近到远，
/// 同距离按中心坐标排序。等级非法时返回空。范围按水平距离计，不看高度。
pub fn scan(tier: u8, origin: [i64; 3], deposits: &[DepositInfo]) -> Vec<Reading> {
    let Some(range) = detector_range(tier) else {
        return Vec::new();
    };
    let limit = i128::from(range) * i128::from(range);
    let mut hits: Vec<(i128, &DepositInfo)> = deposits
        .iter()
        .map(|d| (dist2(origin, d.center), d))
        .filter(|(d2, _)| *d2 <= limit)
        .collect();
    hits.sort_by_key(|a| (a.0, a.1.center));
    hits.into_iter()
        .map(|(_, d)| Reading {
            center: d.center,
            main: d.main.clone(),
            comp: (tier >= 2).then(|| d.comp.clone()),
            band: (tier >= 2).then(|| d.band.clone()),
            remaining: (tier >= 3).then_some(d.remaining),
            root: (tier >= 3).then_some(d.root),
        })
        .collect()
}

/// 手持探测仪：与一级探测器相同。
pub fn scan_handheld(origin: [i64; 3], deposits: &[DepositInfo]) -> Vec<Reading> {
    scan(HANDHELD_TIER, origin, deposits)
}

/// 矿根钻机每块的周期（毫秒）：一、二、三级为 10 秒、5 秒、2.5 秒。
/// 四至六级的速率设计没有给出，返回 `None`。
pub fn drill_period_ms(tier: u8) -> Option<u64> {
    match tier {
        1 => Some(10_000),
        2 => Some(5_000),
        3 => Some(2_500),
        _ => None,
    }
}

/// 装在矿根上的钻机：按成分权重的平滑加权轮询产出，不用随机数。
pub struct Drill {
    period_ms: u64,
    weights: Vec<u32>,
    seq: Weighted,
    progress_ms: u64,
    produced: u64,
}

impl Drill {
    /// 按钻机等级和成分权重（主矿在先）建一台从零开始的钻机。
    pub fn new(tier: u8, weights: &[u32]) -> Option<Self> {
        Self::with_period(drill_period_ms(tier)?, weights)
    }

    /// 以给定周期建钻机，周期为 0 返回 `None`。
    pub fn with_period(period_ms: u64, weights: &[u32]) -> Option<Self> {
        (period_ms > 0).then(|| Self {
            period_ms,
            weights: weights.to_vec(),
            seq: Weighted::new(weights.to_vec()),
            progress_ms: 0,
            produced: 0,
        })
    }

    /// 由存档中的已产块数与当前块的进度恢复，序列位置按已产块数重放得到。
    pub fn restore(tier: u8, weights: &[u32], produced: u64, progress_ms: u64) -> Option<Self> {
        let mut d = Self::new(tier, weights)?;
        if progress_ms >= d.period_ms {
            return None;
        }
        for _ in 0..produced {
            d.seq.next();
        }
        d.produced = produced;
        d.progress_ms = progress_ms;
        Some(d)
    }

    /// 推进游戏时间，返回这段时间内产出的成分序号（对应权重表下标）。
    /// 成分权重全为零时没有产出。
    pub fn advance(&mut self, dt_ms: u64) -> Vec<usize> {
        let total = self.progress_ms + dt_ms;
        let blocks = total / self.period_ms;
        self.progress_ms = total % self.period_ms;
        let mut out = Vec::new();
        for _ in 0..blocks {
            match self.seq.next() {
                Some(i) => {
                    out.push(i);
                    self.produced += 1;
                }
                None => break,
            }
        }
        out
    }

    /// 已产出的块数。
    pub fn produced(&self) -> u64 {
        self.produced
    }

    /// 当前块已累计的毫秒数，小于周期。
    pub fn progress_ms(&self) -> u64 {
        self.progress_ms
    }

    /// 成分权重表。
    pub fn weights(&self) -> &[u32] {
        &self.weights
    }
}
