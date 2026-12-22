//! 汇总：若干机柜换算成一组数字。

use crate::{
    Catalog, Effect, Slot, Source, CHASSIS_POWER, CPU_POWER, MAX_CACHE_KINDS, MAX_INDEX_POINTS,
    MEMORY_POWER,
};

/// 一个机柜（叠起来的整体）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cabinet {
    /// 自下而上的全部插槽，每格 [`SLOTS_PER_BLOCK`](crate::SLOTS_PER_BLOCK) 个。
    pub slots: Vec<Slot>,
    /// 是否满效。为假时整柜给出的数字减半（向下取整），耗电不变。
    pub full: bool,
}

/// 一组机柜的汇总值。不含任何保底值，保底由调用方自己加。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// 每刻算力份数。
    pub units: u32,
    /// 合成订单调度位。
    pub slots: u32,
    /// 索引点。
    pub index_points: u32,
    /// 缓存品种数。
    pub cache_kinds: u32,
    /// 负荷调度规则条数，0 表示没有。
    pub grid_rules: u32,
    /// 负荷调度反应间隔（刻）。
    pub grid_react_ticks: u32,
    /// 用电预测提前分钟数，0 表示没有。
    pub forecast_minutes: u32,
    /// 用电预测重算间隔（刻）。
    pub forecast_every_ticks: u32,
    /// 监控画面路数，0 表示没有。
    pub camera_feeds: u32,
    /// 监控每秒帧数。
    pub camera_fps: u32,
    /// 总耗电。
    pub power: u32,
}

/// 一台设备给出的数字和耗电。目录里没有的标识（例如模组已移除）什么都不给，也不耗电。
fn device(catalog: &Catalog, slot: &Slot) -> (Vec<(Effect, u32)>, u32) {
    match slot {
        Slot::Empty => (Vec::new(), 0),
        Slot::Appliance(id) => catalog
            .appliance(id)
            .map_or((Vec::new(), 0), |a| (a.effects.clone(), a.power)),
        Slot::Server {
            cpu,
            memory,
            software,
        } => {
            let power = CHASSIS_POWER
                + cpu.map_or(0, |t| CPU_POWER[t.index()])
                + memory.map_or(0, |t| MEMORY_POWER[t.index()]);
            let soft = software.as_deref().and_then(|id| catalog.software(id));
            let effects = match (cpu, memory, soft) {
                (Some(cpu), Some(memory), Some(s)) => s
                    .rows
                    .iter()
                    .map(|r| {
                        let tier = match r.source {
                            Source::Cpu => cpu,
                            Source::Memory => memory,
                        };
                        (r.effect, r.values[tier.index()])
                    })
                    .collect(),
                _ => Vec::new(),
            };
            (effects, power)
        }
    }
}

/// “只取最强的一台”的那几类：主值更大的胜出；主值相同时副值更好的胜出，结果与摆放顺序无关。
fn best(current: &mut (u32, u32), candidate: (u32, u32), smaller_is_better: bool) {
    let better_side = if smaller_is_better {
        candidate.1 < current.1
    } else {
        candidate.1 > current.1
    };
    if candidate.0 > current.0 || (candidate.0 == current.0 && candidate.0 > 0 && better_side) {
        *current = candidate;
    }
}

impl Totals {
    /// 汇总若干机柜。结果与机柜和插槽的先后顺序无关。
    pub fn of<'a>(catalog: &Catalog, cabinets: impl IntoIterator<Item = &'a Cabinet>) -> Totals {
        let mut t = Totals::default();
        let (mut grid, mut forecast, mut camera) = ((0, 0), (0, 0), (0, 0));
        for cabinet in cabinets {
            let share = |v: u32| if cabinet.full { v } else { v / 2 };
            let mut sums = [0u32; 4];
            for slot in &cabinet.slots {
                let (effects, power) = device(catalog, slot);
                t.power = t.power.saturating_add(power);
                let get = |e: Effect| effects.iter().find(|x| x.0 == e).map_or(0, |x| x.1);
                for (i, e) in [
                    Effect::Units,
                    Effect::Slots,
                    Effect::IndexPoints,
                    Effect::CacheKinds,
                ]
                .into_iter()
                .enumerate()
                {
                    sums[i] = sums[i].saturating_add(get(e));
                }
                let pick = |main: Effect, side: Effect| (share(get(main)), get(side));
                best(
                    &mut grid,
                    pick(Effect::GridRules, Effect::GridReactTicks),
                    true,
                );
                best(
                    &mut forecast,
                    pick(Effect::ForecastMinutes, Effect::ForecastEveryTicks),
                    true,
                );
                best(
                    &mut camera,
                    pick(Effect::CameraFeeds, Effect::CameraFps),
                    false,
                );
            }
            t.units = t.units.saturating_add(share(sums[0]));
            t.slots = t.slots.saturating_add(share(sums[1]));
            t.index_points = t.index_points.saturating_add(share(sums[2]));
            t.cache_kinds = t.cache_kinds.saturating_add(share(sums[3]));
        }
        t.index_points = t.index_points.min(MAX_INDEX_POINTS);
        t.cache_kinds = t.cache_kinds.min(MAX_CACHE_KINDS);
        (t.grid_rules, t.grid_react_ticks) = grid;
        (t.forecast_minutes, t.forecast_every_ticks) = forecast;
        (t.camera_feeds, t.camera_fps) = camera;
        t
    }
}
