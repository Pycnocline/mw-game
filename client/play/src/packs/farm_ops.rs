//! 农耕适配器的世界侧操作：水源采样、阶段方块同步、收获掉落与准星文字。
//! 成长、杂交与存档规则都在 `mw-mod-farm`，这里只把世界变化翻译成读数和命令。

use crate::look_extra::LookLine;
use crate::pack_ctx::InteractionOutcome;
use crate::packs::farm_data::{ClientGrid, FARMLAND_BLOCK};
use crate::packs::farm_plants::step_plants;
use crate::PackContext;
use mw_crops::{Block as CropBlock, PlotState, Traits, WILD_TRAITS};
use mw_items::ItemStack;
use mw_mod_farm::host::{seed_data, Env, FarmHost, FieldCrop, TRAITS_KEY};
use mw_mod_farm::CellView;
#[cfg(test)]
use mw_mod_terrain::TerrainState;
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent};

pub(crate) use mw_mod_farm::host::crop_stage_of;

/// 计算把耕地上方的方块同步到指定阶段所需的写入：作物换阶段，空架长出后代时换成作物。
/// 上方被别的方块替换时，迟到的阶段变化不能再把它盖掉。
pub(crate) fn crop_sync_edit(
    host: &FarmHost,
    world: &World,
    registry: &Registry,
    farm_pos: BlockPos,
    stage: u8,
) -> Option<(BlockPos, BlockId)> {
    let y = farm_pos.y.checked_add(1)?;
    let above = BlockPos::new(farm_pos.x, y, farm_pos.z);
    let current = registry.def(world.block(above)?)?;
    if !world.may_edit(above) {
        return None;
    }
    let name = host.shown_block(farm_pos, &current.name, stage)?;
    Some((above, registry.lookup(name)?))
}

/// 经地形域把作物方块同步到已开始的阶段。
#[cfg(test)]
pub(crate) fn sync_crop_block(
    host: &FarmHost,
    world: &mut World,
    registry: &Registry,
    terrain: &mut TerrainState,
    farm_pos: BlockPos,
    stage: u8,
    now_ms: u64,
) {
    if let Some(edit) = crop_sync_edit(host, world, registry, farm_pos, stage) {
        crate::actions::commit_terrain_checked(world, registry, terrain, &[edit], now_ms);
    }
}

/// 收获到的种子：带性状时直接放进背包（掉落物带不了附加数据），放不下的按普通种子掉落。
fn give_seeds(ctx: &mut PackContext<'_>, pos: BlockPos, key: &str, count: u32, traits: Traits) {
    let data = seed_data(traits);
    let mut left = count;
    if let (Some(data), Some(id), Some(inv)) = (data, ctx.items.id(key), ctx.inv.as_deref_mut()) {
        let stack = ctx
            .items
            .with_entry(ItemStack::new(id, count), TRAITS_KEY, Some(data));
        left = inv.give(ctx.items, stack).map_or(0, |s| s.count);
        let [growth, fruit, resist] =
            [traits.growth, traits.fruit, traits.resist].map(|v| v.to_string());
        let args = [
            ("growth", growth.as_str()),
            ("fruit", fruit.as_str()),
            ("resist", resist.as_str()),
        ];
        ctx.notices
            .push(crate::i18n::tr_args("play.farm.seed_traits", &args));
    }
    let _ = ctx.drop_by_key(pos, key, left);
}

pub(crate) fn env_of<'a>(ctx: &'a PackContext<'_>) -> Env<'a> {
    Env {
        seed: ctx.seed,
        weather: ctx.weather,
        view: ctx.env,
    }
}

/// 一帧推进：宿主换读数并结算，再把作物阶段变化与树苗生长合批经地形域写回。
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
    let sim = ctx.sim_range;
    let stepped = host.step_in(&grid, env_of(ctx), events, time, &|c| {
        sim.is_none_or(|range| range.contains(c))
    });
    let mut edits = Vec::new();
    for &(pos, stage) in &stepped.sync {
        if let Some(edit) = crop_sync_edit(host, ctx.world, ctx.registry, pos, stage) {
            edits.push(edit);
        }
    }
    step_plants(host, ctx, stepped.grow, stepped.wild_grow, &mut edits);
    ctx.commit_blocks(&edits);
    stepped.ran
}

/// 交互前把该格追到此刻。返回该格是否就绪。
pub(crate) fn refresh_cell(host: &mut FarmHost, ctx: &mut PackContext<'_>, pos: BlockPos) -> bool {
    let grid = ClientGrid {
        world: ctx.world,
        registry: ctx.registry,
    };
    let (ready, stage) = host.refresh(&grid, env_of(ctx), pos, ctx.now_ms);
    if let Some(stage) = stage {
        if let Some((above, block)) = crop_sync_edit(host, ctx.world, ctx.registry, pos, stage) {
            ctx.commit_block(above, block);
        }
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
    let Some(crop) = host.crop_at(farm_pos) else {
        return false;
    };
    let traits = host.traits_at(farm_pos).unwrap_or(WILD_TRAITS);
    let Some(drops) = host.harvest_with_drops(farm_pos, ctx.seed, ctx.now_ms) else {
        return false;
    };
    let above = farm_pos.offset([0, 1, 0]);
    let _ = ctx.drop_by_key(above, crop.produce, drops.produce);
    give_seeds(ctx, above, crop.seed, drops.seeds, traits);
    if let Some(s1) = ctx.registry.lookup(crop.blocks[0]) {
        ctx.commit_block(above, s1);
    }
    true
}

pub(crate) fn format_look(
    cell: &CellView,
    crop: Option<&FieldCrop>,
    block_id: &str,
    traits: Option<Traits>,
) -> Vec<LookLine> {
    let is_crop = crop_stage_of(block_id).is_some();
    let nutrient_s = cell.nutrient.to_string();
    let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
        "play.farm.nutrient",
        &[("value", &nutrient_s)],
    ))];
    if let Some(state) = &cell.state {
        let id = crop.map_or("wheat", |c| c.id);
        let name = crate::i18n::tr(&format!("play.farm.crop.{id}"));
        let name = [("name", name.as_str())];
        let status = match state {
            PlotState::Mature => crate::i18n::tr_args("play.farm.crop_mature", &name),
            PlotState::Growing { stage, .. } => {
                let max = crop.map_or(4, |c| c.stages).to_string();
                let stage = stage.to_string();
                let args = [name[0], ("stage", stage.as_str()), ("max", max.as_str())];
                crate::i18n::tr_args("play.farm.crop_stage", &args)
            }
            PlotState::Blocked(CropBlock::Dry) => crate::i18n::tr_args("play.farm.crop_dry", &name),
            PlotState::Blocked(CropBlock::Dark) => {
                crate::i18n::tr_args("play.farm.crop_dark", &name)
            }
            PlotState::Blocked(CropBlock::Climate(_)) => {
                crate::i18n::tr_args("play.farm.crop_climate", &name)
            }
            PlotState::Blocked(CropBlock::Nutrient { .. }) => {
                crate::i18n::tr_args("play.farm.crop_nutrient", &name)
            }
            PlotState::Blocked(CropBlock::Substrate(s)) => {
                let args = [name[0], ("substrate", s.as_str())];
                crate::i18n::tr_args("play.farm.crop_substrate", &args)
            }
        };
        lines.insert(0, LookLine::brief(status));
        if let Some(t) = traits {
            let [growth, fruit, resist] = [t.growth, t.fruit, t.resist].map(|v| v.to_string());
            let args = [
                ("growth", growth.as_str()),
                ("fruit", fruit.as_str()),
                ("resist", resist.as_str()),
            ];
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.farm.traits",
                &args,
            )));
        }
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

/// 催长棒头点作物：和施一次堆肥一样，付的是棒里的谐。
pub(crate) fn grow_with_wand(
    host: &mut FarmHost,
    pos: BlockPos,
    name: &str,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    use InteractionOutcome as Outcome;
    let edit = crop_stage_of(name).and_then(|_| {
        let inv = ctx.inv.as_deref()?;
        mw_sandbox::wand::spend(
            ctx.items,
            &inv.inv,
            inv.selected,
            mw_sandbox::wand::Focus::Grow,
        )
    });
    let Some(edit) = edit else {
        return Outcome::Ignored;
    };
    let farm_pos = pos.offset([0, -1, 0]);
    refresh_cell(host, ctx, farm_pos);
    if !host.feed_seeded(farm_pos, ctx.now_ms, ctx.seed).0 {
        return Outcome::Ignored;
    }
    if let Some(inv) = ctx.inv.as_deref_mut() {
        inv.inv.set(edit.slot, edit.stack);
    }
    refresh_cell(host, ctx, farm_pos);
    Outcome::Consumed
}
