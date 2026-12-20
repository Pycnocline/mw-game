//! 基因工业：工业蜂场的模块位与功率、定向诱变舱、模板刻录台与培育槽的规则。
//!
//! 时间只取调用方给的游戏毫秒；功率以“每秒”计、份量以 1/4 份为单位，全部为整数运算。

#![deny(missing_docs)]

use crate::{
    build_template, force_mutate, template_genome, AlleleIx, Climate, Gap, GeneBank, Genome,
    Missing, MutationTable, Schema, SiteView, Template,
};

/// 工业蜂场的模块位数。
pub const APIARY_SLOTS: u8 = 4;
/// 工业蜂场自身的基础功率，每秒。
pub const APIARY_BASE_POWER: u32 = 8;
/// 调温与调湿模块合计的数量上限。
pub const CLIMATE_MODULE_CAP: u8 = 2;
/// 增产模块每个的产出加成。
pub const YIELD_BONUS_EACH: u32 = 40;
/// 定向诱变舱的运行时间，毫秒；时间到必定突变。
pub const CHAMBER_MS: u64 = 120_000;
/// 定向诱变舱的功率，每秒。
pub const CHAMBER_POWER: u32 = 64;
/// 定向诱变舱每次消耗的诱变剂份数。
pub const MUTAGEN_PER_RUN: u32 = 1;
/// 培育槽的运行时间，毫秒。
pub const VAT_MS: u64 = 200_000;
/// 培育槽的功率，每秒。
pub const VAT_POWER: u32 = 200;
/// 培育槽每次消耗的培养基份数。
pub const MEDIUM_PER_RUN: u32 = 3;
/// 培育槽每次副产废培养液，单位 1/4 份。
pub const SPENT_MEDIUM_QUARTERS: u32 = 1;

/// 蜂场模块种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    /// 增产模块。
    Yield,
    /// 延寿模块。
    Life,
    /// 调温模块。
    Temp,
    /// 调湿模块。
    Humid,
    /// 循环模块。
    Loop,
}

impl Module {
    /// 模块的物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Yield => "base:apiary_module_yield",
            Self::Life => "base:apiary_module_life",
            Self::Temp => "base:apiary_module_temp",
            Self::Humid => "base:apiary_module_humid",
            Self::Loop => "base:apiary_module_loop",
        }
    }
    /// 每个模块的追加功率，每秒。
    pub fn power(self) -> u32 {
        match self {
            Self::Yield => 8,
            Self::Life => 4,
            Self::Temp | Self::Humid => 6,
            Self::Loop => 2,
        }
    }
    /// 单种模块的数量上限；调温与调湿另有合计上限。
    pub fn cap(self) -> u8 {
        match self {
            Self::Yield => 3,
            Self::Life | Self::Loop => 1,
            Self::Temp | Self::Humid => CLIMATE_MODULE_CAP,
        }
    }
}

/// 装入一台工业蜂场的模块数量。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApiaryModules {
    /// 增产模块数。
    pub yield_boost: u8,
    /// 延寿模块数。
    pub life: u8,
    /// 调温模块数。
    pub temp: u8,
    /// 调湿模块数。
    pub humid: u8,
    /// 循环模块数。
    pub loop_: u8,
}

/// 模块配置不合规的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleError {
    /// 模块总数超过模块位。
    OverSlots {
        /// 实际装入的总数。
        have: u32,
    },
    /// 某种模块超过自身上限。
    OverCap(Module),
    /// 调温与调湿合计超过上限。
    OverClimate {
        /// 实际合计。
        have: u32,
    },
}

impl ApiaryModules {
    fn count(&self, m: Module) -> u8 {
        match m {
            Module::Yield => self.yield_boost,
            Module::Life => self.life,
            Module::Temp => self.temp,
            Module::Humid => self.humid,
            Module::Loop => self.loop_,
        }
    }
    const ALL: [Module; 5] = [
        Module::Yield,
        Module::Life,
        Module::Temp,
        Module::Humid,
        Module::Loop,
    ];
    /// 校验模块位与各上限。
    pub fn validate(&self) -> Result<(), ModuleError> {
        let total: u32 = Self::ALL.iter().map(|m| u32::from(self.count(*m))).sum();
        if total > u32::from(APIARY_SLOTS) {
            return Err(ModuleError::OverSlots { have: total });
        }
        if let Some(m) = Self::ALL.iter().find(|m| self.count(**m) > m.cap()) {
            return Err(ModuleError::OverCap(*m));
        }
        let climate = u32::from(self.temp) + u32::from(self.humid);
        if climate > u32::from(CLIMATE_MODULE_CAP) {
            return Err(ModuleError::OverClimate { have: climate });
        }
        Ok(())
    }
    /// 整台蜂场的功率，每秒：基础加各模块追加。
    pub fn power_per_s(&self) -> u32 {
        APIARY_BASE_POWER
            + Self::ALL
                .iter()
                .map(|m| m.power() * u32::from(self.count(*m)))
                .sum::<u32>()
    }
    /// 产出加成合计。
    pub fn yield_bonus(&self) -> u32 {
        YIELD_BONUS_EACH * u32::from(self.yield_boost)
    }
    /// 蜂的寿命：装了延寿模块则 ×2，否则不变。
    pub fn lifespan_ms(&self, base_ms: u64) -> u64 {
        base_ms.saturating_mul(if self.life > 0 { 2 } else { 1 })
    }
    /// 把温度带、湿度带各按模块数平移，方向由调用方选定（`+1` 升、`-1` 降）；越界夹在带内。
    pub fn shifted_climate(&self, c: Climate, temp_dir: i8, humid_dir: i8) -> Climate {
        let step = |n: u8, d: i8| i8::try_from(n).unwrap_or(0) * d.signum();
        c.shifted(step(self.temp, temp_dir), step(self.humid, humid_dir))
    }
    /// 寿命归零时循环模块留下的（母蜂数，第 1 只雄蜂数），并立即开始下一代；没有该模块则无。
    pub fn loop_leftover(&self) -> Option<(u8, u8)> {
        (self.loop_ > 0).then_some((1, 1))
    }
}

/// 机器耗电：功率（每秒）乘经过的毫秒，除以 1000 向下取整。
pub fn energy(power_per_s: u32, elapsed_ms: u64) -> u64 {
    u64::from(power_per_s) * elapsed_ms / 1000
}

/// 加工类机器的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobError {
    /// 还没运行够时间，尚缺毫秒数。
    NotReady {
        /// 距完成还差的毫秒。
        left_ms: u64,
    },
    /// 诱变条件未满足。
    Blocked(Vec<(usize, Vec<Missing>)>),
    /// 材料不足。
    Short,
    /// 副产物输出空间不足。
    NoOutputSpace,
}

/// 定向诱变舱的一次运行：放入母蜂、雄蜂与 1 份诱变剂后计时。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChamberJob {
    /// 开始运行的游戏时刻，毫秒。
    pub started_ms: u64,
}

/// 开始一次诱变；诱变剂不足 1 份则拒绝。
pub fn chamber_start(mutagen: u32, now_ms: u64) -> Result<ChamberJob, JobError> {
    if mutagen < MUTAGEN_PER_RUN {
        return Err(JobError::Short);
    }
    Ok(ChamberJob { started_ms: now_ms })
}

/// 满 120 秒后必定突变：不掷骰，只要有一条规则条件满足就强制写入结果，返回命中的规则号。
pub fn chamber_finish(
    job: ChamberJob,
    now_ms: u64,
    s: &Schema,
    t: &MutationTable,
    (mother, father): (&Genome, &Genome),
    site: &dyn SiteView,
    child: &mut Genome,
) -> Result<usize, JobError> {
    let left_ms = (job.started_ms + CHAMBER_MS).saturating_sub(now_ms);
    if left_ms > 0 {
        return Err(JobError::NotReady { left_ms });
    }
    force_mutate(s, t, mother, father, site, child).map_err(JobError::Blocked)
}

/// 数据卡：空卡可存一份品系模板。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataCard {
    /// 卡上写入的品系模板；`None` 为空卡。
    pub template: Option<Template>,
}

/// 刻录失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// 卡上已有模板，不是空卡。
    CardNotEmpty,
    /// 有基因位未选定或所选等位尚未登记。
    Gaps(Vec<Gap>),
}

/// 模板刻录台：按基因库已登记的等位逐位选定，写入空数据卡。
pub fn write_template(
    s: &Schema,
    bank: &GeneBank,
    picks: &[Option<AlleleIx>],
    card: &mut DataCard,
) -> Result<(), WriteError> {
    if card.template.is_some() {
        return Err(WriteError::CardNotEmpty);
    }
    card.template = Some(build_template(s, bank, picks).map_err(WriteError::Gaps)?);
    Ok(())
}

/// 培育槽的一次运行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VatJob {
    /// 开始运行的游戏时刻，毫秒。
    pub started_ms: u64,
}

/// 开始培育：需 3 份培养基，且输出口至少留得下 1/4 份废培养液。
pub fn vat_start(medium: u32, spent_free_quarters: u32, now_ms: u64) -> Result<VatJob, JobError> {
    if medium < MEDIUM_PER_RUN {
        return Err(JobError::Short);
    }
    if spent_free_quarters < SPENT_MEDIUM_QUARTERS {
        return Err(JobError::NoOutputSpace);
    }
    Ok(VatJob { started_ms: now_ms })
}

/// 满 200 秒产出一只纯合个体，模板不消耗；同时副产 1/4 份废培养液（返回其 1/4 份数）。
pub fn vat_finish(
    job: VatJob,
    now_ms: u64,
    s: &Schema,
    template: &Template,
) -> Result<(Genome, u32), JobError> {
    let left_ms = (job.started_ms + VAT_MS).saturating_sub(now_ms);
    if left_ms > 0 {
        return Err(JobError::NotReady { left_ms });
    }
    Ok((template_genome(s, template), SPENT_MEDIUM_QUARTERS))
}
