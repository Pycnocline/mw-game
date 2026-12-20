//! 农耕玩法包的区块同步、推进与准星信息格式化辅助。

use crate::look_extra::LookLine;
use crate::packs::farm_data::{
    climate_at, is_watered, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::packs::farm_save::PlotCell;
use crate::PackContext;
use mw_crops::{Block as CropBlock, CropTable, Plot, PlotEnv, PlotEvent, PlotState};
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
    let above = farm_pos.offset([0, 1, 0]);
    let stage = plot.started_stage();
    if let Some(id) = registry.lookup(stage_block_name(stage)) {
        if world.block(above) != Some(id) {
            world.set_block(above, id);
        }
    }
}

pub(crate) fn advance_cell(
    crops: &CropTable,
    cell: &mut PlotCell,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) {
    if ctx.world.block(pos).is_none() {
        return;
    }
    let Some(plot) = cell.plot.as_mut() else {
        return;
    };
    let due = match plot.state() {
        PlotState::Growing { due_ms, .. } => due_ms <= ctx.now_ms,
        PlotState::Blocked(_) => true,
        PlotState::Mature => false,
    };
    if due {
        plot.advance_with_rain(
            ctx.now_ms,
            crops,
            &mut cell.soil,
            &plot_env(ctx, pos),
            100,
            |at| rain_window(ctx.weather, ctx.seed, ctx.env, at),
        );
    }
    sync_crop_block(ctx.world, ctx.registry, pos, plot);
}

fn plot_env(ctx: &PackContext<'_>, pos: BlockPos) -> PlotEnv<'static> {
    PlotEnv {
        climate: climate_at(ctx.seed, pos),
        watered: is_watered(ctx.world, ctx.registry, pos),
        below2: None,
    }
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
    let Some(plot) = cell.plot.as_mut() else {
        return false;
    };
    let mut env = plot_env(ctx, farm_pos);
    plot.advance_with_rain(ctx.now_ms, crops, &mut cell.soil, &env, 100, |at| {
        rain_window(ctx.weather, ctx.seed, ctx.env, at)
    });
    env.watered |= rain_window(ctx.weather, ctx.seed, ctx.env, ctx.now_ms).0;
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
