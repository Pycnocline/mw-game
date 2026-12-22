//! 农耕适配器的世界侧操作：水源采样、阶段方块同步、收获掉落与准星文字。
//! 成长、杂交与存档规则都在 `mw-mod-farm`，这里只把世界变化翻译成读数和命令。

use crate::look_extra::LookLine;
use crate::packs::farm_data::{
    ClientGrid, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::PackContext;
use mw_crops::{Block as CropBlock, PlotState};
use mw_mod_farm::host::{grow_edits, sapling_blocks, Env, FarmHost};
use mw_mod_farm::CellView;
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World, WorldEvent};

pub(crate) use mw_mod_farm::host::{crop_stage_of, stage_block_name};

/// 把作物方块同步到已开始的阶段。作物被别的方块替换时，迟到的阶段变化不能再把它盖掉。
pub(crate) fn sync_crop_block(
    world: &mut World,
    registry: &Registry,
    farm_pos: BlockPos,
    stage: u8,
) {
    let Some(y) = farm_pos.y.checked_add(1) else {
        return;
    };
    let above = BlockPos::new(farm_pos.x, y, farm_pos.z);
    let Some(id) = world.block(above) else {
        return;
    };
    let Some(current) = registry.def(id).and_then(|d| crop_stage_of(&d.name)) else {
        return;
    };
    if stage != current {
        if let Some(block) = registry.lookup(stage_block_name(stage)) {
            world.set_block(above, block);
        }
    }
}

pub(crate) fn env_of<'a>(ctx: &'a PackContext<'_>) -> Env<'a> {
    Env {
        seed: ctx.seed,
        weather: ctx.weather,
        view: ctx.env,
    }
}

/// 同步宿主列出的作物方块。
pub(crate) fn sync_all(ctx: &mut PackContext<'_>, sync: &[(BlockPos, u8)]) {
    for &(pos, stage) in sync {
        sync_crop_block(ctx.world, ctx.registry, pos, stage);
    }
}

/// 一帧推进：宿主换读数并结算，再同步变化了的作物方块。
pub(crate) fn step_frame(
    host: &mut FarmHost,
    ctx: &mut PackContext<'_>,
    events: &[WorldEvent],
    time: Interval,
) -> bool {
    let grid = ClientGrid {
        world: ctx.world,
        registry: ctx.registry,
    };
    let stepped = host.step(&grid, env_of(ctx), events, time);
    sync_all(ctx, &stepped.sync);
    for pos in stepped.grow {
        grow_sapling(host, ctx, pos);
    }
    stepped.ran
}

/// 到期的树苗长成树；已经不是树苗的忽略，树干被挡住的过一阵再试。
fn grow_sapling(host: &mut FarmHost, ctx: &mut PackContext<'_>, pos: BlockPos) {
    let name_at = |p: BlockPos| {
        let id = ctx.world.block(p)?;
        Some(ctx.registry.def(id)?.name.clone())
    };
    let Some(name) = name_at(pos).filter(|n| sapling_blocks().any(|s| s == n)) else {
        return;
    };
    let Some(edits) = grow_edits(ctx.seed, pos, &name, &name_at) else {
        host.plant_sapling(pos, ctx.now_ms);
        return;
    };
    for (at, block) in edits {
        if let Some(id) = ctx.registry.lookup(block) {
            ctx.world.set_block(at, id);
        }
    }
}

/// 交互前把该格追到此刻。返回该格是否就绪。
pub(crate) fn refresh_cell(host: &mut FarmHost, ctx: &mut PackContext<'_>, pos: BlockPos) -> bool {
    let grid = ClientGrid {
        world: ctx.world,
        registry: ctx.registry,
    };
    let (ready, stage) = host.refresh(&grid, env_of(ctx), pos, ctx.now_ms);
    if let Some(stage) = stage {
        sync_crop_block(ctx.world, ctx.registry, pos, stage);
    }
    ready
}

/// 收获：宿主结算后，在作物位置掉落并把作物退回阶段 1。
pub(crate) fn harvest_cell(
    host: &mut FarmHost,
    ctx: &mut PackContext<'_>,
    farm_pos: BlockPos,
) -> bool {
    refresh_cell(host, ctx, farm_pos);
    let Some(count) = host.harvest(farm_pos, ctx.now_ms) else {
        return false;
    };
    let above = farm_pos.offset([0, 1, 0]);
    let _ = ctx.drop_by_key(above, PRODUCE_WHEAT, count);
    let _ = ctx.drop_by_key(above, SEED_WHEAT, 1);
    if let Some(s1) = ctx.registry.lookup(CROP_STAGE_BLOCKS[0]) {
        ctx.world.set_block(above, s1);
    }
    true
}

pub(crate) fn format_look(cell: &CellView, block_id: &str) -> Vec<LookLine> {
    let is_crop = crop_stage_of(block_id).is_some();
    let nutrient_s = cell.nutrient.to_string();
    let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
        "play.farm.nutrient",
        &[("value", &nutrient_s)],
    ))];
    if let Some(state) = &cell.state {
        let status = match state {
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
                crate::i18n::tr_args("play.farm.wheat_substrate", &[("name", s)])
            }
        };
        lines.insert(0, LookLine::brief(status));
    } else if !is_crop && block_id == FARMLAND_BLOCK {
        lines.push(LookLine::detail(crate::i18n::tr("play.farm.plant_hint")));
    }
    lines
}

#[cfg(test)]
mod irrigation_tests;
#[cfg(test)]
mod support;
#[cfg(test)]
mod weather_tests;
