//! 法阵与仪式（后续批）：缓转台、药草蒸馏器、规划杖、晴空与伐林仪式、药草精、谐肥、
//! 三种新熬釜基料与药效，以及十一种纯装饰方块的属性。
//!
//! 数值只取登记册说明列（均为“提议”）：缓转台每 10 秒转换一个方块；蒸馏 2 束药草加 100 毫升水
//! 出 1 份药草精，8 秒、每秒 8 能；晴空 10 分钟；基料占 2 点，水息与耐热时长 ×2，负重上限 +25%。
//! 全部整数，只看游戏毫秒。

use crate::magic_ritual_circles_2::CAULDRON_POINTS;
use crate::RiteError;
use std::collections::BTreeSet;

/// 缓转台转换周期（游戏毫秒）。
pub const TRANSMUTE_MS: u64 = 10_000;
/// 缓转台作用的相邻格数。
pub const TRANSMUTE_NEIGHBOURS: usize = 8;
/// 蒸馏一批的药草束数。
pub const DISTILL_HERBS: u32 = 2;
/// 蒸馏一批的水（毫升）。
pub const DISTILL_WATER_ML: u32 = 100;
/// 蒸馏一批耗时（游戏毫秒）。
pub const DISTILL_MS: u64 = 8_000;
/// 蒸馏时每秒耗能。
pub const DISTILL_POWER: u64 = 8;
/// 晴空仪式持续时间（游戏毫秒）：10 分钟。
pub const CLEAR_MS: u64 = 600_000;
/// 药草精占熬釜的点数。
pub const EXTRACT_POINTS: u32 = 1;
/// 一份药草精顶替的药草束数。
pub const EXTRACT_REPLACES: u32 = 2;
/// 新熬釜基料占的点数。
pub const BASE_POINTS: u32 = 2;
/// 水息与耐热药效的时长倍数。
pub const DURATION_MULT: u64 = 2;
/// 负重药效提高的上限百分比。
pub const CARRY_PCT: u32 = 25;
/// 新增的三种基料与对应药剂：水息、耐热、负重。
pub const BASES: [(&str, &str); 3] = [
    ("base:brew_base_breath", "base:potion_breath"),
    ("base:brew_base_heat", "base:potion_heat"),
    ("base:brew_base_carry", "base:potion_carry"),
];

/// 缓转台：无需供电，每 10 秒按配方转换相邻 8 格内的一个方块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transmuter {
    timer_ms: u64,
}

impl Transmuter {
    /// 经过 `dt_ms` 毫秒；`around` 为相邻 8 格的方块标识，`recipes` 为（原方块，新方块）数据表。
    /// 每到一个周期转换第一个能转的格子；没有可转的格子时本周期作废，计时清零。返回（格下标，新方块）。
    pub fn step(
        &mut self,
        dt_ms: u64,
        around: &mut [String; TRANSMUTE_NEIGHBOURS],
        recipes: &[(&str, &str)],
    ) -> Vec<(usize, String)> {
        self.timer_ms += dt_ms;
        let mut done = Vec::new();
        while self.timer_ms >= TRANSMUTE_MS {
            self.timer_ms -= TRANSMUTE_MS;
            let hit = around
                .iter()
                .enumerate()
                .find_map(|(i, b)| recipes.iter().find(|(f, _)| f == b).map(|(_, t)| (i, *t)));
            match hit {
                Some((i, to)) => {
                    around[i] = to.to_owned();
                    done.push((i, to.to_owned()));
                }
                None => self.timer_ms = 0,
            }
        }
        done
    }
}

/// 药草蒸馏器：2 束药草加 100 毫升水蒸成 1 份药草精，8 秒、每秒 8 能。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Distillery {
    left_ms: Option<u64>,
}

impl Distillery {
    /// 开一批：原料够才扣料并开始，否则不扣。
    pub fn start(&mut self, herbs: &mut u32, water_ml: &mut u32) -> Result<(), RiteError> {
        if self.left_ms.is_some() {
            return Err(RiteError::Refused("正在蒸馏".into()));
        }
        if *herbs < DISTILL_HERBS || *water_ml < DISTILL_WATER_ML {
            return Err(RiteError::Insufficient(
                DISTILL_HERBS.saturating_sub(*herbs) + DISTILL_WATER_ML.saturating_sub(*water_ml),
            ));
        }
        *herbs -= DISTILL_HERBS;
        *water_ml -= DISTILL_WATER_ML;
        self.left_ms = Some(DISTILL_MS);
        Ok(())
    }

    /// 经过 `dt_ms` 毫秒，`powered` 为供电是否足额；断电不前进。返回（出的药草精数，耗能毫单位）：每秒 8 能即每毫秒 8 毫能，不做取整，长步短步总量一致。
    pub fn step(&mut self, dt_ms: u64, powered: bool) -> (u32, u64) {
        let Some(left) = self.left_ms else {
            return (0, 0);
        };
        if !powered {
            return (0, 0);
        }
        let used = dt_ms.min(left);
        self.left_ms = (left > used).then_some(left - used);
        (u32::from(self.left_ms.is_none()), used * DISTILL_POWER)
    }
}

/// 规划杖：投影法阵所需刻线位置，返回还缺的位置（按坐标排序），不放置方块。
pub fn missing_marks(required: &[(i32, i32)], placed: &BTreeSet<(i32, i32)>) -> Vec<(i32, i32)> {
    let mut m: Vec<(i32, i32)> = required
        .iter()
        .copied()
        .filter(|p| !placed.contains(p))
        .collect();
    m.sort_unstable();
    m.dedup();
    m
}

/// 晴空仪式（一阶）：范围内 10 分钟无降水，只作用于范围。
pub fn rain_blocked(started_ms: u64, now_ms: u64, in_range: bool) -> bool {
    in_range && now_ms >= started_ms && now_ms - started_ms < CLEAR_MS
}

/// 一棵树。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    /// 是否成熟。
    pub mature: bool,
    /// 采伐可得原木数。
    pub logs: u32,
}

/// 伐林仪式（二阶）：范围内成熟树木一次性采伐成原木并回种树苗；未成熟的不动。
/// 返回（原木总数，回种的树苗数）。
pub fn timber_ritual(trees: &[Tree]) -> (u32, u32) {
    trees
        .iter()
        .filter(|t| t.mature)
        .fold((0, 0), |(l, s), t| (l + t.logs, s + 1))
}

/// 加入一个新基料：占 2 点，超出熬釜容量拒绝；返回新的占用点数。
pub fn add_base(used: u32) -> Result<u32, RiteError> {
    used.checked_add(BASE_POINTS)
        .filter(|&n| n <= CAULDRON_POINTS)
        .ok_or(RiteError::NoCapacity)
}

/// 加入药草精：占 1 点，顶替 2 束药草；超出容量拒绝。
pub fn add_extract(used: u32) -> Result<u32, RiteError> {
    used.checked_add(EXTRACT_POINTS)
        .filter(|&n| n <= CAULDRON_POINTS)
        .ok_or(RiteError::NoCapacity)
}

/// 水息：水下呼吸时长 ×2。
pub fn breath_ms(base_ms: u64) -> u64 {
    base_ms * DURATION_MULT
}

/// 耐热：高温区停留时长 ×2。
pub fn heat_stay_ms(base_ms: u64) -> u64 {
    base_ms * DURATION_MULT
}

/// 负重：负重上限 +25%，向下取整。
pub fn carry_limit(base: u32) -> u32 {
    base + base * CARRY_PCT / 100
}

/// 谐肥：施于作物一次推进 1 个生长阶段，不超过最后一个阶段。
pub fn fertilize(stage: u32, last_stage: u32) -> u32 {
    (stage + 1).min(last_stage)
}

/// 纯装饰方块的属性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecorProps {
    /// 方块标识。
    pub id: &'static str,
    /// 是否可染色。
    pub dyeable: bool,
    /// 是否发光。
    pub glows: bool,
}

/// 本组十一种纯装饰方块；全部无功能，不参与法阵判定，不改变谐场与稳定度。
pub const DECOR_LATER: [DecorProps; 11] = [
    decor("base:deco_quartz_block", true, false),
    decor("base:deco_quartz_pillar", true, false),
    decor("base:deco_quartz_chiseled", true, false),
    decor("base:deco_float_candle", true, true),
    decor("base:deco_crystal_block", false, false),
    decor("base:deco_crystal_slab", false, false),
    decor("base:deco_aged_brick", false, false),
    decor("base:deco_aged_cobble", false, false),
    decor("base:deco_aged_slab", false, false),
    decor("base:deco_glow_stone", true, true),
    decor("base:deco_statue", true, false),
];

const fn decor(id: &'static str, dyeable: bool, glows: bool) -> DecorProps {
    DecorProps { id, dyeable, glows }
}
