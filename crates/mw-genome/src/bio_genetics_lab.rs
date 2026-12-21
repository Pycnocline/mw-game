//! 基因实验室：取样台、基因库登记、注入台、驯化舱与花色杂交的规则。
//!
//! 时间只取调用方给的游戏毫秒；流体以微份计（1 份 = 120 微份），全部为整数运算，不掷骰。

#![deny(missing_docs)]

use crate::{
    inject, raise_ordered, sample_allele, AlleleIx, GeneBank, Genome, GenomeError, Schema,
};

/// 一份流体或耗材的微份数。
pub const PORTION_MICRO: u32 = 120;
/// 取样台的运行时间，毫秒。
pub const SAMPLE_MS: u64 = 30_000;
/// 取样台每次消耗的提取液，微份（1 份）。
pub const SAMPLE_EXTRACT_MICRO: u32 = PORTION_MICRO;
/// 注入台的运行时间，毫秒。
pub const INJECT_MS: u64 = 60_000;
/// 注入台每次消耗的载体液，微份（1/2 份）。
pub const INJECT_VECTOR_MICRO: u32 = PORTION_MICRO / 2;
/// 驯化舱每次投药的间隔，毫秒。
pub const ACCLIM_DOSE_MS: u64 = 600_000;
/// 驯化舱每次投药消耗的驯化剂，微份（1 份）。
pub const ACCLIM_AGENT_MICRO: u32 = PORTION_MICRO;
/// 驯化舱每提高一档容差所需的投药次数。
pub const ACCLIM_DOSES_PER_STEP: u8 = 4;
/// 耐温、耐湿容差的上限档。
pub const TOLERANCE_CAP: u16 = 2;
/// 花色环的色相档数。
pub const HUE_COUNT: u8 = 12;
/// 花的明度档数。
pub const BRIGHTNESS_LEVELS: u8 = 3;
/// 色环上的色相名，按环序：红、橙、黄、黄绿、绿、青绿、青、天蓝、蓝、紫、品红、玫红。
pub const HUES: [&str; 12] = [
    "red", "orange", "yellow", "lime", "green", "teal", "cyan", "azure", "blue", "violet",
    "magenta", "rose",
];

/// 实验室机器的错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabError {
    /// 基因组或基因位不合基因表。
    Genome(GenomeError),
    /// 材料不足，尚缺微份数。
    Short {
        /// 缺少的微份。
        missing_micro: u32,
    },
    /// 所选等位尚未登记进基因库。
    NotRegistered,
    /// 容差已在上限。
    AtCap,
    /// 还没运行够时间，尚缺毫秒数。
    NotReady {
        /// 距完成还差的毫秒。
        left_ms: u64,
    },
}

fn pay(have_micro: u32, need_micro: u32) -> Result<u32, LabError> {
    have_micro
        .checked_sub(need_micro)
        .ok_or_else(|| LabError::Short {
            missing_micro: need_micro - have_micro,
        })
}

/// 距完成还差的毫秒；已满则为零。
pub fn left_ms(started_ms: u64, duration_ms: u64, now_ms: u64) -> u64 {
    started_ms
        .saturating_add(duration_ms)
        .saturating_sub(now_ms)
}

/// 取样台：满 30 秒后取出所选基因位的表现等位，必定成功；个体被消耗，返回（表现等位，剩余提取液微份）。
pub fn sample(
    s: &Schema,
    g: &Genome,
    locus: usize,
    extract_micro: u32,
    (started_ms, now_ms): (u64, u64),
) -> Result<(AlleleIx, u32), LabError> {
    g.validate(s).map_err(LabError::Genome)?;
    if locus >= s.loci.len() {
        return Err(LabError::Genome(GenomeError::Allele { locus, ix: 0 }));
    }
    let left = pay(extract_micro, SAMPLE_EXTRACT_MICRO)?;
    match left_ms(started_ms, SAMPLE_MS, now_ms) {
        0 => Ok((sample_allele(s, g, locus), left)),
        left_ms => Err(LabError::NotReady { left_ms }),
    }
}

/// 基因库终端登记样本；已登记过返回 `false`。
pub fn register_sample(bank: &mut GeneBank, s: &Schema, locus: usize, a: AlleleIx) -> bool {
    bank.register(s, locus, a)
}

/// 注入台：满 60 秒后把目标基因位两份等位都改为所选的已登记等位；返回剩余载体液微份。
pub fn inject_registered(
    s: &Schema,
    bank: &GeneBank,
    g: &mut Genome,
    (locus, a): (usize, AlleleIx),
    vector_micro: u32,
    (started_ms, now_ms): (u64, u64),
) -> Result<u32, LabError> {
    if !bank.contains(s, locus, a) {
        return Err(LabError::NotRegistered);
    }
    let left = pay(vector_micro, INJECT_VECTOR_MICRO)?;
    if let left_ms @ 1.. = left_ms(started_ms, INJECT_MS, now_ms) {
        return Err(LabError::NotReady { left_ms });
    }
    inject(s, g, locus, a).map_err(LabError::Genome)?;
    Ok(left)
}

/// 驯化舱里一只个体的投药进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Acclimator {
    /// 当前这一档已投药次数。
    pub doses: u8,
}

impl Acclimator {
    /// 投药一次（调用方每 10 分钟调一次）：消耗 1 份驯化剂，满四次后该位容差加一档，上限 2。
    /// 返回（本次是否升档，剩余驯化剂微份）；容差已在上限则不消耗。
    pub fn dose(
        &mut self,
        s: &Schema,
        g: &mut Genome,
        locus: usize,
        agent_micro: u32,
    ) -> Result<(bool, u32), LabError> {
        g.validate(s).map_err(LabError::Genome)?;
        let cur = *g
            .genes
            .get(locus)
            .ok_or(LabError::Genome(GenomeError::Allele { locus, ix: 0 }))?;
        if g.expressed(s, locus) >= TOLERANCE_CAP && cur.is_pure() {
            return Err(LabError::AtCap);
        }
        let left = pay(agent_micro, ACCLIM_AGENT_MICRO)?;
        self.doses += 1;
        if self.doses < ACCLIM_DOSES_PER_STEP {
            return Ok((false, left));
        }
        raise_ordered(s, g, locus).map_err(LabError::Genome)?;
        self.doses = 0;
        Ok((true, left))
    }
}

/// 杂交后的色相：取双亲在色环上较短弧的中点；两段弧等长取从母本出发、编号递增方向的中点；
/// 弧长为奇数时从母本沿较短弧走弧长的一半向下取整步。
pub fn hue_mix(mother: u8, father: u8) -> u8 {
    let (m, f) = (mother % HUE_COUNT, father % HUE_COUNT);
    let fwd = (f + HUE_COUNT - m) % HUE_COUNT;
    if fwd <= HUE_COUNT / 2 {
        (m + fwd / 2) % HUE_COUNT
    } else {
        (m + HUE_COUNT - (HUE_COUNT - fwd) / 2) % HUE_COUNT
    }
}

/// 色相对应花的标识，例如 `base:flower_red`；越界取模。
pub fn flower_id(hue: u8) -> String {
    format!("base:flower_{}", HUES[usize::from(hue % HUE_COUNT)])
}

/// 色相对应染料的标识，例如 `base:dye_red`；越界取模。
pub fn dye_id(hue: u8) -> String {
    format!("base:dye_{}", HUES[usize::from(hue % HUE_COUNT)])
}
