//! 后期模块：木制蜂箱的手工蜂框、工业蜂场模块、温室控制器模块与农场管理器模块。
//!
//! 时间只取调用方给的游戏毫秒，耐久按蜂箱周期扣减；概率以万分点表示，
//! 全部为整数运算，同样输入得到同样结果。数值均为提议值。

use mw_genome::bio_breeding_genome::cycles_elapsed;
use mw_genome::Climate;

/// 手工蜂框的耐久点数。
pub const FRAME_DURABILITY: u32 = 60;
/// 手工蜂框每个蜂箱周期扣除的耐久。
pub const FRAME_WEAR_PER_CYCLE: u32 = 1;
/// 突变概率的增变倍率，百分数。
pub const MUTATE_PERCENT: u32 = 150;
/// 增变蜂框对寿命的改变，周期。
pub const MUTATE_FRAME_LIFE_CYCLES: i32 = -2;
/// 延寿蜂框对寿命的改变，周期。
pub const LIFE_FRAME_LIFE_CYCLES: i32 = 4;
/// 增产蜂框与温室收获模块的产出加成，百分点。
pub const YIELD_BONUS_POINTS: u32 = 20;
/// 每产下这么多次后代，蜂场增变模块消耗 1 份诱变剂。
pub const OFFSPRING_PER_MUTAGEN: u64 = 4;
/// 蜂场授粉模块装上后的树木授粉半径，格；未装为 6。
pub const POLLINATE_RADIUS_MODULE: u32 = 12;
/// 未装蜂场授粉模块的树木授粉半径，格。
pub const POLLINATE_RADIUS_BASE: u32 = 6;
/// 蜂场授粉模块装上后的授粉概率，万分点。
pub const POLLINATE_BP_MODULE: u32 = 1600;
/// 未装蜂场授粉模块的授粉概率，万分点。
pub const POLLINATE_BP_BASE: u32 = 800;
/// 蜂场筛粉模块装上后的花粉团产出，千分件每周期。
pub const POLLEN_MILLI_MODULE: u32 = 600;
/// 未装筛粉模块的花粉团产出，千分件每周期。
pub const POLLEN_MILLI_BASE: u32 = 200;

/// 木制蜂箱的六种手工蜂框。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// 调湿蜂框：湿度带平移一档。
    Humid,
    /// 增变蜂框：突变概率 ×1.5，寿命 −2 周期。
    Mutate,
    /// 稳定蜂框：本箱不发生突变。
    Stable,
    /// 增产蜂框：产出加成 +20。
    Yield,
    /// 延寿蜂框：寿命 +4 周期。
    Life,
    /// 调温蜂框：温度带平移一档。
    Climate,
}

impl Frame {
    /// 物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Humid => "base:hive_frame_humid",
            Self::Mutate => "base:hive_frame_mutate",
            Self::Stable => "base:hive_frame_stable",
            Self::Yield => "base:hive_frame_yield",
            Self::Life => "base:hive_frame_life",
            Self::Climate => "base:hive_frame_climate",
        }
    }
}

/// 蜂框剩余耐久：自 `installed_ms` 起每个周期扣 1 点，扣完为 0。
pub fn frame_durability(installed_ms: u64, now_ms: u64) -> u32 {
    let used = cycles_elapsed(installed_ms, now_ms).saturating_mul(FRAME_WEAR_PER_CYCLE);
    FRAME_DURABILITY.saturating_sub(used)
}

/// 蜂框只在耐久未尽时生效。
pub fn frame_active(installed_ms: u64, now_ms: u64) -> bool {
    frame_durability(installed_ms, now_ms) > 0
}

/// 调湿或调温蜂框对气候的平移：`dir` 取 +1 或 −1（由放置者选定），其他蜂框不改气候。
pub fn frame_shift(f: Frame, c: Climate, dir: i8) -> Climate {
    let d = dir.clamp(-1, 1);
    match f {
        Frame::Humid => c.shifted(0, d),
        Frame::Climate => c.shifted(d, 0),
        _ => c,
    }
}

/// 一组生效蜂框下的突变概率（万分点）：有稳定蜂框为 0，否则有增变蜂框按 ×1.5 向下取整，上限 10,000。
pub fn frame_mutation_bp(base_bp: u32, frames: &[Frame]) -> u32 {
    if frames.contains(&Frame::Stable) {
        0
    } else if frames.contains(&Frame::Mutate) {
        (base_bp * MUTATE_PERCENT / 100).min(10_000)
    } else {
        base_bp.min(10_000)
    }
}

/// 一组生效蜂框下的寿命（周期）：增变 −2，延寿 +4，不低于 0。
pub fn frame_lifespan(base_cycles: u32, frames: &[Frame]) -> u32 {
    let delta: i32 = frames
        .iter()
        .map(|f| match f {
            Frame::Mutate => MUTATE_FRAME_LIFE_CYCLES,
            Frame::Life => LIFE_FRAME_LIFE_CYCLES,
            _ => 0,
        })
        .sum();
    u32::try_from((i64::from(base_cycles) + i64::from(delta)).max(0)).unwrap_or(0)
}

/// 蜂框对蜂箱工效的百分数：增产蜂框 100 + 20，否则 100。
pub fn frame_yield_percent(frames: &[Frame]) -> u32 {
    100 + if frames.contains(&Frame::Yield) {
        YIELD_BONUS_POINTS
    } else {
        0
    }
}

/// 工业蜂场的四种模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiaryModule {
    /// 增变：突变概率 ×1.5，追加功率每秒 6。
    Mutate,
    /// 稳定：不发生突变，追加功率每秒 2。
    Stable,
    /// 授粉：半径 6 增至 12，概率 800 增至 1,600，追加功率每秒 4。
    Pollinate,
    /// 筛粉：花粉团 200 增至 600 千分件并自动进输出格，追加功率每秒 2。
    Sieve,
}

/// 蜂场模块装入失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallError {
    /// 同种模块上限 1 个。
    Duplicate,
    /// 增变与稳定互斥。
    Exclusive,
}

impl ApiaryModule {
    /// 物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Mutate => "base:apiary_module_mutate",
            Self::Stable => "base:apiary_module_stable",
            Self::Pollinate => "base:apiary_module_pollinate",
            Self::Sieve => "base:apiary_module_sieve",
        }
    }
    /// 追加功率，每秒点数。
    pub fn power_w(self) -> u32 {
        match self {
            Self::Mutate => 6,
            Self::Stable | Self::Sieve => 2,
            Self::Pollinate => 4,
        }
    }
}

/// 能否把 `m` 装入已装模块 `installed`。
pub fn apiary_install(installed: &[ApiaryModule], m: ApiaryModule) -> Result<(), InstallError> {
    if installed.contains(&m) {
        return Err(InstallError::Duplicate);
    }
    let rival = match m {
        ApiaryModule::Mutate => Some(ApiaryModule::Stable),
        ApiaryModule::Stable => Some(ApiaryModule::Mutate),
        _ => None,
    };
    match rival {
        Some(r) if installed.contains(&r) => Err(InstallError::Exclusive),
        _ => Ok(()),
    }
}

/// 已装蜂场模块的追加功率总和，每秒点数。
pub fn apiary_extra_power_w(installed: &[ApiaryModule]) -> u32 {
    installed.iter().map(|m| m.power_w()).sum()
}

/// 蜂场模块下的突变概率（万分点）：稳定为 0，增变 ×1.5 向下取整，上限 10,000。
pub fn apiary_mutation_bp(base_bp: u32, installed: &[ApiaryModule]) -> u32 {
    if installed.contains(&ApiaryModule::Stable) {
        0
    } else if installed.contains(&ApiaryModule::Mutate) {
        (base_bp * MUTATE_PERCENT / 100).min(10_000)
    } else {
        base_bp.min(10_000)
    }
}

/// 累计产下后代数从 `before` 增至 `after` 期间，增变模块应消耗的诱变剂份数：每满 4 次 1 份。
pub fn mutagen_due(before: u64, after: u64) -> u64 {
    after / OFFSPRING_PER_MUTAGEN - before.min(after) / OFFSPRING_PER_MUTAGEN
}

/// 树木授粉的（半径，概率万分点）：装了授粉模块为（12，1,600），否则（6，800）。
pub fn pollination(installed: &[ApiaryModule]) -> (u32, u32) {
    if installed.contains(&ApiaryModule::Pollinate) {
        (POLLINATE_RADIUS_MODULE, POLLINATE_BP_MODULE)
    } else {
        (POLLINATE_RADIUS_BASE, POLLINATE_BP_BASE)
    }
}

/// 花粉团每周期产出（千分件）与是否自动进输出格：装了筛粉模块为（600，是），否则（200，否）。
pub fn pollen_output(installed: &[ApiaryModule]) -> (u32, bool) {
    if installed.contains(&ApiaryModule::Sieve) {
        (POLLEN_MILLI_MODULE, true)
    } else {
        (POLLEN_MILLI_BASE, false)
    }
}

mod greenhouse;
pub use greenhouse::*;
