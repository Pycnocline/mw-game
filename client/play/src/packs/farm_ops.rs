//! 农耕玩法包的区块同步、推进与准星信息格式化辅助。

use crate::look_extra::LookLine;
use crate::packs::farm_data::{
    climate_at, sample_water, Water, WaterChanges, CROP_STAGE_BLOCKS, DRY, FARMLAND_BLOCK,
    PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::packs::farm_save::PlotCell;
use crate::PackContext;
use mw_crops::{Block as CropBlock, CropTable, Plot, PlotEnv, PlotEvent, PlotState, Soil};
use mw_runtime::local::Interval;
use mw_world::environment::{EnvironmentView, WeatherRegistry, WEATHER_WINDOW_MS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World};

pub(crate) fn stage_block_name(stage: u8) -> &'static str {
    let idx = usize::from(stage.clamp(1, 4)) - 1;
    CROP_STAGE_BLOCKS[idx]
}

pub(crate) fn crop_stage_of(name: &str) -> Option<u8> {
    CROP_STAGE_BLOCKS
        .iter()
        .position(|&b| b == name)
        .map(|i| (i + 1) as u8)
}

pub(crate) fn sync_crop_block(
    world: &mut World,
    registry: &Registry,
    farm_pos: BlockPos,
    plot: &Plot,
) {
    let Some(y) = farm_pos.y.checked_add(1) else {
        return;
    };
    let above = BlockPos::new(farm_pos.x, y, farm_pos.z);
    let Some(id) = world.block(above) else {
        return;
    };
    // 作物被别的方块替换时，迟到的阶段变化不能再把它盖掉。
    let Some(stage) = registry.def(id).and_then(|d| crop_stage_of(&d.name)) else {
        return;
    };
    let next = plot.started_stage();
    if next != stage {
        if let Some(block) = registry.lookup(stage_block_name(next)) {
            world.set_block(above, block);
        }
    }
}

pub(crate) fn advance_cell(
    crops: &CropTable,
    cell: &mut PlotCell,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
    time: Interval,
    refresh: Option<&WaterChanges>,
) {
    let Some(plot) = cell.plot.as_mut() else {
        return;
    };
    let previous = cell.water;
    // 旧档没有水源记录，第一次加载耕地区块时以实地采样补齐。
    if previous.is_none() && ctx.world.block(pos).is_none() {
        return;
    }
    let water = match (previous, refresh) {
        (Some(cached), None) => cached,
        (prior, changes) => sample_water(
            ctx.world,
            ctx.registry,
            pos,
            prior.unwrap_or(DRY),
            changes.unwrap_or(&WaterChanges::new()),
        ),
    };
    let due = match plot.state() {
        PlotState::Growing { due_ms, .. } => due_ms <= time.to,
        PlotState::Blocked(_) => true,
        PlotState::Mature => false,
    };
    let stage = plot.started_stage();
    cell.water = Some(water);
    if due {
        let env = PlotEnv {
            climate: climate_at(ctx.seed, pos),
            watered: water != DRY,
            below2: None,
        };
        advance_growth(crops, plot, &mut cell.soil, time, env, previous, |at| {
            rain_window(ctx.weather, ctx.seed, ctx.env, at)
        });
    }
    if refresh.is_some() || stage != plot.started_stage() {
        sync_crop_block(ctx.world, ctx.registry, pos, plot);
    }
}

/// 新水源从变更时刻起生效。旧档首次采样前没有更早的灌溉信息，沿用首次样本。
fn advance_growth(
    crops: &CropTable,
    plot: &mut Plot,
    soil: &mut Soil,
    time: Interval,
    mut env: PlotEnv<'_>,
    previous: Option<Water>,
    rain: impl Fn(u64) -> (bool, u64),
) {
    let current = env.watered;
    let old = previous.map_or(current, |counts| counts != DRY);
    // 固定灌溉覆盖整段时可跳过所有天气查询。跨越变更则按两个半开区间分别取水。
    env.watered = old && current;
    plot.advance_with_rain(time.to, crops, soil, &env, 100, |at| {
        if at < time.from && old != current {
            let (wet, end) = if old { (true, u64::MAX) } else { rain(at) };
            (wet, end.min(time.from - 1))
        } else if current {
            (true, u64::MAX)
        } else {
            rain(at)
        }
    });
}

pub(crate) fn interact_cell(
    crops: &CropTable,
    cell: &mut PlotCell,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) {
    let time = Interval {
        from: ctx.now_ms,
        to: ctx.now_ms,
    };
    advance_cell(crops, cell, pos, ctx, time, Some(&WaterChanges::new()));
}

/// 天气边界归新窗口。帧起点的实际天气可能由指令设置，不能把它倒推到过去。
fn rain_window(reg: &WeatherRegistry, seed: i64, view: &EnvironmentView, at: u64) -> (bool, u64) {
    let start = at / WEATHER_WINDOW_MS * WEATHER_WINDOW_MS;
    let mut through = start.saturating_add(WEATHER_WINDOW_MS - 1);
    if (start..=at).contains(&view.sim_ms) {
        return (view.precipitation >= 50, through);
    }
    if at < view.sim_ms {
        through = through.min(view.sim_ms - 1);
    }
    let wet = reg
        .natural_at(seed as u64, at)
        .is_some_and(|s| s.precipitation >= 50);
    (wet, through)
}

pub(crate) fn harvest_cell(
    crops: &CropTable,
    cell: &mut PlotCell,
    farm_pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> bool {
    interact_cell(crops, cell, farm_pos, ctx);
    let Some(plot) = cell.plot.as_mut() else {
        return false;
    };
    let env = PlotEnv {
        climate: climate_at(ctx.seed, farm_pos),
        watered: cell.water.is_some_and(|w| w != DRY)
            || rain_window(ctx.weather, ctx.seed, ctx.env, ctx.now_ms).0,
        below2: None,
    };
    let Some(event) = plot.harvest(ctx.now_ms, crops, &mut cell.soil, &env, 100) else {
        return false;
    };
    let yield_count = match event {
        PlotEvent::Harvest { items, .. } => items.max(1),
        PlotEvent::Blocked { .. } => 1,
    };
    let above = farm_pos.offset([0, 1, 0]);
    let _ = ctx.drop_by_key(above, PRODUCE_WHEAT, yield_count);
    let _ = ctx.drop_by_key(above, SEED_WHEAT, 1);
    if let Some(s1) = ctx.registry.lookup(CROP_STAGE_BLOCKS[0]) {
        ctx.world.set_block(above, s1);
    }
    true
}

pub(crate) fn format_look(cell: &PlotCell, block_id: &str) -> Vec<LookLine> {
    let is_crop = crop_stage_of(block_id).is_some();
    let nutrient_s = cell.soil.nutrient.to_string();
    let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
        "play.farm.nutrient",
        &[("value", &nutrient_s)],
    ))];
    if let Some(plot) = &cell.plot {
        let status = match plot.state() {
            PlotState::Mature => crate::i18n::tr("play.farm.wheat_mature"),
            PlotState::Growing { stage, .. } => {
                let stage_s = stage.to_string();
                crate::i18n::tr_args("play.farm.wheat_stage", &[("stage", &stage_s)])
            }
            PlotState::Blocked(CropBlock::Dry) => crate::i18n::tr("play.farm.wheat_dry"),
            PlotState::Blocked(CropBlock::Climate(_)) => crate::i18n::tr("play.farm.wheat_climate"),
            PlotState::Blocked(CropBlock::Nutrient { .. }) => {
                crate::i18n::tr("play.farm.wheat_nutrient")
            }
            PlotState::Blocked(CropBlock::Substrate(s)) => {
                crate::i18n::tr_args("play.farm.wheat_substrate", &[("name", &s)])
            }
        };
        lines.insert(0, LookLine::brief(status));
    } else if !is_crop && block_id == FARMLAND_BLOCK {
        lines.push(LookLine::detail(crate::i18n::tr("play.farm.plant_hint")));
    }
    lines
}

#[cfg(test)]
mod weather_tests;

#[cfg(test)]
mod irrigation_tests;
