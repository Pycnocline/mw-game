//! 单机农耕适配器的树苗、自然植物与堆肥催熟处理。
//! 成长与状态规则均在 `mw-mod-farm`；这里只负责世界读数、方块写入、消耗物品与准星文案。

use crate::look_extra::LookLine;
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::farm_data::ClientGrid;
use mw_mod_farm::host::{
    grow_edits_varied, has_water_within, is_sapling_block, rain_window, CompostResult, FarmHost,
    PlantBlock, WildPlantKind, SAPLING_STAGES,
};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Precipitation, AIR};
use mw_worldgen::water_tone::precipitation_at;

fn is_raining_at(ctx: &PackContext<'_>, pos: BlockPos) -> bool {
    let kind = precipitation_at(ctx.seed, i64::from(pos.x), i64::from(pos.z));
    if kind.at_height(pos.y) != Precipitation::Rain {
        return false;
    }
    rain_window(ctx.weather, ctx.seed, ctx.env, ctx.now_ms).0
}

fn name_at(
    world: &mw_world::World,
    registry: &mw_world::Registry,
    pos: BlockPos,
) -> Option<String> {
    let id = world.block(pos)?;
    Some(registry.def(id)?.name.clone())
}

/// 在目标格上方种下树苗，并以世界种子记录多阶段成长计时。
pub(crate) fn handle_plant_sapling(
    host: &mut FarmHost,
    pos: BlockPos,
    sapling: &'static str,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let above = pos.offset([0, 1, 0]);
    let Some(block) = ctx.registry.lookup(sapling) else {
        return InteractionOutcome::Ignored;
    };
    if ctx.world.block(above) != Some(AIR) || !ctx.world.may_edit(above) || !ctx.consume_held(1) {
        return InteractionOutcome::Ignored;
    }
    ctx.commit_block(above, block);
    host.plant_sapling_seeded(above, ctx.now_ms, ctx.seed);
    InteractionOutcome::Consumed
}

/// 种植自然植物：藤蔓悬于目标下方一格，仙人掌与芦苇立于目标上方一格。
pub(crate) fn handle_plant_wild(
    host: &mut FarmHost,
    kind: WildPlantKind,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let target = match kind {
        WildPlantKind::Vine => pos.offset([0, -1, 0]),
        WildPlantKind::Cactus | WildPlantKind::Reed => pos.offset([0, 1, 0]),
        // 浆果丛没有对应的手持种法。
        WildPlantKind::Berry => return InteractionOutcome::Ignored,
    };
    let Some(block) = ctx.registry.lookup(kind.block_name()) else {
        return InteractionOutcome::Ignored;
    };
    if ctx.items.id(kind.item_key()).is_none()
        || ctx.world.block(target) != Some(AIR)
        || !ctx.world.may_edit(target)
        || !ctx.consume_held(1)
    {
        return InteractionOutcome::Ignored;
    }
    ctx.commit_block(target, block);
    host.plant_wild(target, kind, ctx.now_ms, ctx.seed);
    InteractionOutcome::Consumed
}

/// 对树苗施用堆肥催熟；仅在生效时消耗 1 份堆肥。
pub(crate) fn handle_feed_sapling(
    host: &mut FarmHost,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    if host.feed_sapling(pos, ctx.now_ms, ctx.seed) == CompostResult::NotApplicable {
        return InteractionOutcome::Ignored;
    }
    ctx.consume_held(1);
    InteractionOutcome::Consumed
}

/// 对自然植物施用堆肥催熟；仅在生效时消耗 1 份堆肥。
pub(crate) fn handle_feed_wild(
    host: &mut FarmHost,
    pos: BlockPos,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    if host.feed_wild(pos, ctx.now_ms, ctx.seed) == CompostResult::NotApplicable {
        return InteractionOutcome::Ignored;
    }
    ctx.consume_held(1);
    InteractionOutcome::Consumed
}

/// 结算一帧内到期的树苗成树与自然植物生长，将可写入的方块追加到 `edits`。
pub(crate) fn step_plants(
    host: &mut FarmHost,
    ctx: &mut PackContext<'_>,
    grow: Vec<(BlockPos, u64)>,
    wild_grow: Vec<BlockPos>,
    edits: &mut Vec<(BlockPos, BlockId)>,
) {
    for (pos, salt) in grow {
        let lookup = |p: BlockPos| name_at(ctx.world, ctx.registry, p);
        let Some(name) = lookup(pos).filter(|n| is_sapling_block(n)) else {
            continue;
        };
        let Some(tree_edits) = grow_edits_varied(ctx.seed, salt, pos, &name, &lookup) else {
            host.defer_sapling(pos, ctx.now_ms, ctx.seed, salt);
            continue;
        };
        for (at, block) in tree_edits {
            if let Some(id) = ctx.registry.lookup(block) {
                if ctx.world.block(at).is_some() && ctx.world.may_edit(at) {
                    edits.push((at, id));
                }
            }
        }
    }
    for pos in wild_grow {
        let wet = {
            let grid = ClientGrid {
                world: ctx.world,
                registry: ctx.registry,
            };
            is_raining_at(ctx, pos)
                || has_water_within(&grid, pos, 1)
                || has_water_within(&grid, pos.offset([0, -1, 0]), 1)
        };
        let lookup = |p: BlockPos| name_at(ctx.world, ctx.registry, p);
        if let Some((at, block)) = host.wild_step(pos, ctx.now_ms, ctx.seed, wet, &lookup) {
            if let Some(id) = ctx.registry.lookup(block) {
                if ctx.world.block(at).is_some() && ctx.world.may_edit(at) {
                    edits.push((at, id));
                }
            }
        }
    }
}

/// 拆除树苗或自然植物时清理宿主跟踪，返回 `Ignored` 让底座处理常规掉落。
pub(crate) fn on_break_plant(
    host: &mut FarmHost,
    pos: BlockPos,
    block_name: &str,
) -> InteractionOutcome {
    if is_sapling_block(block_name) {
        host.remove_sapling(pos);
    } else if WildPlantKind::from_block(block_name).is_some() {
        host.remove_wild(pos);
    }
    InteractionOutcome::Ignored
}

/// 准星查看树苗或自然植物时的状态文案。
pub(crate) fn look_plant(host: &FarmHost, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
    if is_sapling_block(block_id) {
        let Some(state) = host.sapling(pos) else {
            return Vec::new();
        };
        let line = match state.blocked {
            Some(PlantBlock::Dark) => crate::i18n::tr("play.farm.sapling_dark"),
            Some(PlantBlock::Space) => crate::i18n::tr("play.farm.sapling_space"),
            _ => {
                let stage = (state.stage + 1).min(SAPLING_STAGES).to_string();
                let max = SAPLING_STAGES.to_string();
                crate::i18n::tr_args(
                    "play.farm.sapling_stage",
                    &[("stage", &stage), ("max", &max)],
                )
            }
        };
        let mut lines = vec![LookLine::brief(line)];
        if state.blocked != Some(PlantBlock::Dark) {
            lines.push(LookLine::detail(crate::i18n::tr(
                "play.farm.sapling_compost_hint",
            )));
        }
        return lines;
    }
    if WildPlantKind::from_block(block_id).is_some() {
        let line = match host.wild_plant(pos) {
            Some(state) => match state.blocked {
                Some(PlantBlock::Dark) => crate::i18n::tr("play.farm.plant_dark"),
                Some(PlantBlock::Space) => crate::i18n::tr("play.farm.plant_space"),
                Some(PlantBlock::Dry) => crate::i18n::tr("play.farm.plant_dry"),
                _ => {
                    let max = state.max_height.to_string();
                    crate::i18n::tr_args("play.farm.plant_growing", &[("max", &max)])
                }
            },
            None => crate::i18n::tr("play.farm.plant_mature"),
        };
        return vec![LookLine::brief(line)];
    }
    Vec::new()
}

impl crate::game::VoxelGame {
    /// 右键手持树苗/自然植物瞄准可种植基座时，先经玩法包登记种植，避免被常规放方块旁路。
    /// 返回 `true` 表示已由玩法包消费，调用方应跳过 `place_block` 与 `use_target`。
    pub(crate) fn try_plant_on_place(
        &mut self,
        input: &mw_player::FrameInput,
        action: Option<mw_player::UseAction>,
        target: Option<mw_player::Hit>,
        io: &mut crate::pack_dispatch::PackStepIO<'_, '_>,
    ) -> bool {
        if !input.use_pressed || !matches!(action, Some(mw_player::UseAction::Place(_))) {
            return false;
        }
        let Some(hit) = target else {
            return false;
        };
        let target_pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let is_plant = {
            let Some(block_name) = self
                .block(target_pos)
                .and_then(|b| self.registry.def(b).map(|d| d.name.as_str()))
            else {
                return false;
            };
            let held_key = io.survival.as_deref().and_then(|s| {
                let stack = s.inv.held()?;
                Some(s.items.get(stack.item).key.as_str())
            });
            matches!(
                mw_mod_farm::host::use_kind(block_name, held_key),
                Some(
                    mw_mod_farm::host::UseKind::PlantSapling(_)
                        | mw_mod_farm::host::UseKind::PlantWild(_)
                )
            )
        };
        is_plant && self.dispatch_use_block(target_pos, hit.normal, io)
    }
}
