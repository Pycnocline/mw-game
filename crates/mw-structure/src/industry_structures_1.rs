//! 工业结构规则（1/2）：炉膛工位、动态炉温、冷却器、端口解析与开批阻塞原因。
//!
//! 全部为整数运算，只依赖调用方传入的游戏时间增量（毫秒）。炉温内部用毫度记账，
//! 功率为每秒单位数，电量为毫单位（一毫秒一单位每秒恰为一毫单位）。

use crate::blueprint::{Blueprint, PortKind, Slot};

/// 炉膛最少节数。
pub const CHAMBER_MIN: u32 = 3;
/// 炉膛最多节数。
pub const CHAMBER_MAX: u32 = 7;
/// 配方温度达到该毫度（2,000 度）及以上的产物是热锭。
pub const HOT_INGOT_MDEG: u32 = 2_000_000;
/// 冷却器每块热锭耗时（毫秒）。
pub const COOL_MS_PER_INGOT: u64 = 5_000;
/// 冷却器每块热锭耗冷却液（毫升）。
pub const COOLANT_ML_PER_INGOT: u64 = 30;
/// 升温速度，毫度每毫秒（每秒 100 度）。
pub const RISE_MDEG_PER_MS: u32 = 100;
/// 降温速度，毫度每毫秒（每秒 50 度）。
pub const FALL_MDEG_PER_MS: u32 = 50;

/// 炉膛 `segments` 节对应的工位数：3 节 1 个，每多 2 节加 1 个；超出 3 至 7 节返回 `None`。
pub fn chamber_stations(segments: u32) -> Option<u32> {
    (CHAMBER_MIN..=CHAMBER_MAX)
        .contains(&segments)
        .then(|| 1 + (segments - CHAMBER_MIN) / 2)
}

/// 配方温度（毫度）是否产出热锭，热锭只能进冷却位。
pub fn is_hot_ingot(recipe_mdeg: u32) -> bool {
    recipe_mdeg >= HOT_INGOT_MDEG
}

/// 超温奖励后的批时长：开工炉温每超出配方温度 500 度减 10%，最多减 30%。
pub fn overtemp_duration_ms(base_ms: u64, recipe_mdeg: u32, temp_mdeg: u32) -> u64 {
    let steps = u64::from(temp_mdeg.saturating_sub(recipe_mdeg) / 500_000);
    base_ms * (100 - (steps * 10).min(30)) / 100
}

/// 动态炉温：升温、保温、降温与累计耗能。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Furnace {
    temp_mdeg: u32,
    target_mdeg: u32,
    heat_power: u64,
    /// 耗能，单位四分之一毫单位，保证任意步长切分结果一致。
    energy_q: u128,
}

impl Furnace {
    /// 冷炉，目标温度 `target_mdeg`，加热功率 `heat_power`（单位每秒）。
    pub fn new(target_mdeg: u32, heat_power: u64) -> Self {
        Self {
            temp_mdeg: 0,
            target_mdeg,
            heat_power,
            energy_q: 0,
        }
    }

    /// 当前炉温（毫度）。
    pub fn temp_mdeg(&self) -> u32 {
        self.temp_mdeg
    }

    /// 累计耗能（毫单位，向下取整）。
    pub fn energy(&self) -> u128 {
        self.energy_q / 4
    }

    /// 修改目标温度（毫度），不改变当前炉温。
    pub fn set_target(&mut self, target_mdeg: u32) {
        self.target_mdeg = target_mdeg;
    }

    /// 推进 `dt_ms` 毫秒。供电时升至目标后保温，耗能为加热功率的四分之一；断电降温不耗能。
    pub fn step(&mut self, mut dt_ms: u64, powered: bool) {
        let fall = u64::from(FALL_MDEG_PER_MS);
        if !powered {
            self.temp_mdeg = u64::from(self.temp_mdeg).saturating_sub(fall * dt_ms) as u32;
            return;
        }
        if self.temp_mdeg > self.target_mdeg {
            let over = u64::from(self.temp_mdeg - self.target_mdeg);
            let used = over.div_ceil(fall).min(dt_ms);
            self.temp_mdeg = self
                .temp_mdeg
                .saturating_sub((fall * used) as u32)
                .max(self.target_mdeg);
            dt_ms -= used;
        }
        let gap = u64::from(self.target_mdeg.saturating_sub(self.temp_mdeg));
        let rise_ms = gap.div_ceil(u64::from(RISE_MDEG_PER_MS)).min(dt_ms);
        let rise = (u64::from(RISE_MDEG_PER_MS) * rise_ms).min(gap);
        self.temp_mdeg += rise as u32;
        self.energy_q += u128::from(self.heat_power * 4 * rise_ms);
        self.energy_q += u128::from(self.heat_power * (dt_ms - rise_ms));
    }
}

/// 一次冷却的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoolOutcome {
    /// 完成冷却的热锭数。
    pub cooled: u64,
    /// 消耗的冷却液（毫升）。
    pub coolant_ml: u64,
    /// 总耗时（毫秒），逐块冷却。
    pub duration_ms: u64,
}

/// 冷却器处理 `hot_ingots` 块热锭，冷却液只有 `coolant_ml` 毫升，不足一块的量不开新块。
pub fn cool(hot_ingots: u64, coolant_ml: u64) -> CoolOutcome {
    let cooled = hot_ingots.min(coolant_ml / COOLANT_ML_PER_INGOT);
    CoolOutcome {
        cooled,
        coolant_ml: cooled * COOLANT_ML_PER_INGOT,
        duration_ms: cooled * COOL_MS_PER_INGOT,
    }
}

/// 按方块名解析出的端口：种类与档位（物料口、耗材口、排放口无档位）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortSpec {
    /// 端口种类。
    pub kind: PortKind,
    /// 流体口与能量口的档位。
    pub tier: Option<u8>,
}

/// 解析端口方块名，例如 `base:port_energy_t3`；不是端口返回 `None`。
pub fn parse_port(name: &str) -> Option<PortSpec> {
    let key = name.strip_prefix("base:port_")?;
    let plain = |kind| Some(PortSpec { kind, tier: None });
    match key {
        "item_in" => return plain(PortKind::ItemIn),
        "item_out" => return plain(PortKind::ItemOut),
        "supply" => return plain(PortKind::Supply),
        "exhaust" => return plain(PortKind::Exhaust),
        _ => {}
    }
    let (head, tier) = key.rsplit_once("_t")?;
    let tier: u8 = tier.parse().ok().filter(|t| (1..=7).contains(t))?;
    let kind = match head {
        "fluid_in" => PortKind::FluidIn,
        "fluid_out" => PortKind::FluidOut,
        "energy" => PortKind::Power,
        _ => return None,
    };
    Some(PortSpec {
        kind,
        tier: Some(tier),
    })
}

/// 能量口按输入面检查：线路档位高于口档位即过压，该面隔离。
pub fn energy_face_overvoltage(port_tier: u8, line_tier: u8) -> bool {
    line_tier > port_tier
}

/// 空白蓝图记录的内容摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlankRecord {
    /// 外壳格数（含伸缩段每节与尾部的外壳格，按最少节数计）。
    pub shell_cells: usize,
    /// 端口格数。
    pub ports: usize,
    /// 是否声明伸缩段。
    pub telescoping: bool,
}

/// 把一张蓝图记录进空白蓝图：外壳格、端口与伸缩段，伸缩段按最少节数展开。
pub fn record_blueprint(bp: &Blueprint) -> BlankRecord {
    let (mut shells, mut ports) = (0, 0);
    let mut count = |cells: &[crate::blueprint::Cell], times: usize| {
        for c in cells {
            match c.slot {
                Slot::Shell { .. } => shells += times,
                Slot::Port { .. } => ports += times,
            }
        }
    };
    count(&bp.cells, 1);
    if let Some(t) = &bp.telescope {
        count(&t.cells, t.min as usize);
        count(&t.tail, 1);
    }
    BlankRecord {
        shell_cells: shells,
        ports,
        telescoping: bp.telescope.is_some(),
    }
}

/// 开新批被阻塞的原因，写进订单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartBlock {
    /// 耗材口缺料，附耗材名。
    MissingSupply(String),
    /// 排放口放不下本批副产物。
    ExhaustFull,
}

impl StartBlock {
    /// 订单里显示的原因文字。
    pub fn reason(&self) -> String {
        match self {
            Self::MissingSupply(name) => format!("缺{name}"),
            Self::ExhaustFull => "排放口已满".to_owned(),
        }
    }
}

/// 开新批检查：`missing_supply` 为缺少的耗材名；排放口剩余容量须不小于本批副产物量。
pub fn start_block(
    missing_supply: Option<&str>,
    exhaust_free: u64,
    batch_exhaust: u64,
) -> Option<StartBlock> {
    if let Some(name) = missing_supply {
        return Some(StartBlock::MissingSupply(name.to_owned()));
    }
    (exhaust_free < batch_exhaust).then_some(StartBlock::ExhaustFull)
}
