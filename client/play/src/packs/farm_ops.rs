//! 农耕玩法包的区块同步、推进与准星信息格式化辅助。

use crate::look_extra::LookLine;
use crate::packs::farm_data::{
    climate_at, is_watered, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::packs::farm_save::PlotCell;
use crate::PackContext;
use mw_crops::{Block as CropBlock, CropTable, PlotEnv, PlotEvent, PlotState};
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
    state: &PlotState,
) {
    let above = farm_pos.offset([0, 1, 0]);
    let stage = match state {
        PlotState::Mature => 4,
        PlotState::Growing { stage, .. } => *stage,
        PlotState::Blocked(_) => return,
    };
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
    if cell.plot.is_none() || ctx.world.block(pos).is_none() {
        return;
    }
    let watered = is_watered(ctx.world, ctx.registry, pos, ctx.env.precipitation >= 50);
    let env = PlotEnv {
        climate: climate_at(ctx.seed, pos),
        watered,
        below2: None,
    };
    if let Some(plot) = cell.plot.as_mut() {
        let _ = plot.advance_to(ctx.now_ms, crops, &mut cell.soil, &env, 100, false);
        let st = plot.state();
        sync_crop_block(ctx.world, ctx.registry, pos, &st);
    }
}

pub(crate) fn harvest_cell(
    crops: &CropTable,
    cell: &mut PlotCell,
    farm_pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> bool {
    let watered = is_watered(
        ctx.world,
        ctx.registry,
        farm_pos,
        ctx.env.precipitation >= 50,
    );
    let Some(plot) = cell.plot.as_mut() else {
        return false;
    };
    let env = PlotEnv {
        climate: climate_at(ctx.seed, farm_pos),
        watered,
        below2: None,
    };
    let _ = plot.advance_to(ctx.now_ms, crops, &mut cell.soil, &env, 100, false);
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
