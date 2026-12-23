//! 农耕的现场读数：把世界采样与天气交给 `mw-mod-farm` 的 [`FarmSite`]。
//! 水源只在步进时采样，模块在同一步内按这些读数分区间结算。

use super::data::climate_at;
use crate::{FarmSite, Pos};
use mw_crops::plant::{jitter_percent, pos_subject, PURPOSE_CROP_PACING};
use mw_genome::Climate;
use mw_world::environment::{natural_span, EnvironmentView, WeatherRegistry};
use mw_world::BlockPos;
use mw_world::Precipitation;
use mw_worldgen::water_tone::precipitation_at;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// 一块地的灌溉读数：`from` 之前沿用 `old`，之后用 `cur`。
#[derive(Clone, Copy)]
struct Reading {
    old: bool,
    cur: bool,
    from: u64,
}

/// 站点读数的内部状态，只经 [`SharedSite`] 访问。
pub struct Readings {
    seed: i64,
    weather: WeatherRegistry,
    view: Option<EnvironmentView>,
    beds: BTreeMap<Pos, Reading>,
    lit: BTreeMap<Pos, bool>,
    fixed_climate: Option<Climate>,
}

/// 与模块共享的读数。模块只读，宿主在每步开头更新。
#[derive(Clone)]
pub struct SharedSite(Arc<Mutex<Readings>>);

/// 方块坐标换成模块坐标。
pub fn pos_of(pos: BlockPos) -> Pos {
    Pos::new(pos.x, pos.y, pos.z)
}

/// 模块坐标换成方块坐标。
pub fn block_of(pos: Pos) -> BlockPos {
    BlockPos::new(pos.x, pos.y, pos.z)
}

impl Default for SharedSite {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedSite {
    /// 空读数。
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Readings {
            seed: 0,
            weather: WeatherRegistry::new(),
            view: None,
            beds: BTreeMap::new(),
            lit: BTreeMap::new(),
            fixed_climate: None,
        })))
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Readings> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// 每步开头更新世界种子、天气表和当前环境。
    pub fn refresh_env(&self, seed: i64, weather: &WeatherRegistry, view: &EnvironmentView) {
        let mut r = self.lock();
        r.seed = seed;
        r.weather = weather.clone();
        r.view = Some(view.clone());
    }
    /// 记录一块地本步的灌溉读数，从 `from` 起换用 `cur`。
    pub fn set(&self, pos: BlockPos, old: bool, cur: bool, from: u64) {
        self.lock()
            .beds
            .insert(pos_of(pos), Reading { old, cur, from });
    }
    /// 步进结束后把读数定为已生效，下一步不再重放变更时刻。
    pub fn settle(&self) {
        for r in self.lock().beds.values_mut() {
            r.old = r.cur;
        }
    }
    /// 测试里固定气候，避免世界种子的格网气候干扰手算数值。
    pub fn fix_climate(&self, climate: Climate) {
        self.lock().fixed_climate = Some(climate);
    }
    /// 记录一块地本步的光照读数。
    pub fn set_lit(&self, pos: BlockPos, lit: bool) {
        self.lock().lit.insert(pos_of(pos), lit);
    }
    /// 忘掉一块地的读数。
    pub fn forget(&self, pos: BlockPos) {
        let mut r = self.lock();
        let key = pos_of(pos);
        r.beds.remove(&key);
        r.lit.remove(&key);
    }
    /// 清空全部地块读数。
    pub fn clear(&self) {
        let mut r = self.lock();
        r.beds.clear();
        r.lit.clear();
    }
}

impl FarmSite for SharedSite {
    fn ready(&self, pos: Pos) -> bool {
        self.lock().beds.contains_key(&pos)
    }
    fn climate(&self, pos: Pos) -> Climate {
        if let Some(c) = self.lock().fixed_climate {
            return c;
        }
        climate_at(self.lock().seed, block_of(pos))
    }
    fn irrigated(&self, pos: Pos, at: u64) -> (bool, u64) {
        let Some(r) = self.lock().beds.get(&pos).copied() else {
            return (false, u64::MAX);
        };
        if at < r.from && r.old != r.cur {
            (r.old, r.from - 1)
        } else {
            (r.cur, u64::MAX)
        }
    }
    fn raining(&self, pos: Pos, at: u64) -> (bool, u64) {
        let r = self.lock();
        let block = block_of(pos);
        let kind = precipitation_at(r.seed, i64::from(block.x), i64::from(block.z));
        if kind.at_height(block.y) != Precipitation::Rain {
            return (false, u64::MAX);
        }
        r.view.as_ref().map_or((false, u64::MAX), |v| {
            rain_window(&r.weather, r.seed, v, at)
        })
    }
    fn lit(&self, pos: Pos) -> bool {
        let r = self.lock();
        if r.fixed_climate.is_some() {
            return true;
        }
        r.lit.get(&pos).copied().unwrap_or(true)
    }
    fn stage_pacing(&self, pos: Pos, stage: u8, at: u64) -> u32 {
        let seed = {
            let r = self.lock();
            if r.fixed_climate.is_some() {
                return 100;
            }
            r.seed
        };
        jitter_percent(
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            (u64::from(stage) << 32) ^ at,
            PURPOSE_CROP_PACING,
            75,
            125,
        )
    }
}

/// 天气边界归新区间。帧起点的实际天气可能由指令或睡觉设置，不能把它倒推到过去。
/// 返回 `at` 时是否足量降雨，以及这个结论仍有效的最后一毫秒。
pub fn rain_window(
    reg: &WeatherRegistry,
    seed: i64,
    view: &EnvironmentView,
    at: u64,
) -> (bool, u64) {
    let span = natural_span(seed as u64, at);
    let mut through = span.until_ms.saturating_sub(1).max(at);
    if (span.from_ms..=at).contains(&view.sim_ms) {
        return (view.precipitation >= 50, through);
    }
    if at < view.sim_ms {
        through = through.min(view.sim_ms - 1);
    }
    let wet = reg.get(span.id).is_some_and(|s| s.precipitation >= 50);
    (wet, through)
}
