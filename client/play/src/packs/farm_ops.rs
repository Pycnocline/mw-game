//! 农耕适配器的世界侧操作：水源采样、阶段方块同步、收获掉落与准星文字。
//! 成长、杂交与存档规则都在 `mw-mod-farm`，这里只把世界变化翻译成读数和命令。

use crate::look_extra::LookLine;
use crate::packs::farm_data::{
    sample_water, source_changed, water_changes, Water, WaterChanges, CROP_STAGE_BLOCKS, DRY,
    FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::packs::farm_site::{block_of, pos_of, SharedSite};
use crate::PackContext;
use mw_crops::{Block as CropBlock, PlotState};
use mw_mod_farm::{CellView, FarmSystem, Pos};
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, ChunkPos, Registry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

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

pub(crate) fn cell_arg(pos: BlockPos) -> String {
    format!("{},{},{}", pos.x, pos.y, pos.z)
}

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

/// 水源缓存与脏区块：只属于单机现场，不是农田规则。
#[derive(Default)]
pub(crate) struct WaterBook {
    pub cache: BTreeMap<BlockPos, Water>,
    pub dirty: BTreeSet<ChunkPos>,
}

impl WaterBook {
    /// 采样一块地并写入读数。区块未读入且没有缓存时返回 `false`，该地块暂停成长。
    fn sample(
        &mut self,
        ctx: &PackContext<'_>,
        site: &SharedSite,
        pos: BlockPos,
        time: Interval,
        changes: Option<&WaterChanges>,
    ) -> bool {
        let previous = self.cache.get(&pos).copied();
        if previous.is_none() && ctx.world.block(pos).is_none() {
            return false;
        }
        let water = match (previous, changes) {
            (Some(cached), None) => cached,
            (prior, changes) => sample_water(
                ctx.world,
                ctx.registry,
                pos,
                prior.unwrap_or(DRY),
                changes.unwrap_or(&WaterChanges::new()),
            ),
        };
        let cur = water != DRY;
        site.set(pos, previous.map_or(cur, |w| w != DRY), cur, time.from);
        self.cache.insert(pos, water);
        true
    }
}

/// 一帧推进：先给每块地换读数，再让模块按读数结算，最后同步变化了的作物方块。
pub(crate) fn step_frame(
    farm: &mut FarmSystem,
    site: &SharedSite,
    book: &mut WaterBook,
    ctx: &mut PackContext<'_>,
    events: &[WorldEvent],
    time: Interval,
) -> bool {
    let changes = water_changes(ctx.world, ctx.registry, events, &mut book.dirty);
    if time.to == time.from && book.dirty.is_empty() {
        return false;
    }
    site.refresh_env(ctx.seed, ctx.weather, ctx.env);
    let before: BTreeMap<Pos, u8> = farm.stages().into_iter().collect();
    let mut synced = BTreeSet::new();
    for &pos in before.keys() {
        let at = block_of(pos);
        let refresh = source_changed(at, &book.dirty);
        let wanted = time.to > time.from || refresh;
        if wanted && book.sample(ctx, site, at, time, refresh.then_some(&changes)) && refresh {
            synced.insert(pos);
        }
    }
    farm.advance(time.to);
    site.settle();
    for (pos, stage) in farm.stages() {
        if synced.contains(&pos) || before.get(&pos) != Some(&stage) {
            sync_crop_block(ctx.world, ctx.registry, block_of(pos), stage);
        }
    }
    book.dirty.clear();
    true
}

/// 交互前把该格追到此刻：以空变更重采水源，再推进模块。返回该格是否就绪。
pub(crate) fn refresh_cell(
    farm: &mut FarmSystem,
    site: &SharedSite,
    book: &mut WaterBook,
    ctx: &mut PackContext<'_>,
    pos: BlockPos,
) -> bool {
    let time = Interval {
        from: ctx.now_ms,
        to: ctx.now_ms,
    };
    site.refresh_env(ctx.seed, ctx.weather, ctx.env);
    let ready = book.sample(ctx, site, pos, time, Some(&WaterChanges::new()));
    farm.advance(ctx.now_ms);
    site.settle();
    if ready {
        if let Some(cell) = farm.cell_at(pos_of(pos)).filter(|c| c.state.is_some()) {
            sync_crop_block(ctx.world, ctx.registry, pos, cell.stage);
        }
    }
    ready
}

/// 收获：模块按此刻水源和降雨结算，余量入仓后立刻取出掉在作物位置。
pub(crate) fn harvest_cell(
    farm: &mut FarmSystem,
    site: &SharedSite,
    book: &mut WaterBook,
    ctx: &mut PackContext<'_>,
    farm_pos: BlockPos,
) -> bool {
    refresh_cell(farm, site, book, ctx, farm_pos);
    let arg = cell_arg(farm_pos);
    if farm.run(ctx.now_ms, &format!("harvest {arg}")).is_err() {
        return false;
    }
    let stock = farm.output(PRODUCE_WHEAT);
    if stock > 0 {
        let _ = farm.run(ctx.now_ms, &format!("take {PRODUCE_WHEAT} {stock}"));
    }
    let above = farm_pos.offset([0, 1, 0]);
    let _ = ctx.drop_by_key(above, PRODUCE_WHEAT, (stock as u32).max(1));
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
