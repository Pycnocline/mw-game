//! 农耕玩法包的单机适配器：耕地开垦、种植、收割与存档。
//! 成长、土壤和存档规则全部在 `mw-mod-farm`；这里只持有世界侧的读数与方块同步。

use crate::look_extra::LookLine;
use crate::pack::GameplayPack;
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::farm_data::{
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN, PRODUCE_WHEAT, SEED_WHEAT,
};
use crate::packs::farm_ops::{crop_stage_of, format_look, harvest_cell, refresh_cell, step_frame};
use glam::IVec3;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_farm::host::{use_kind, FarmHost, UseKind};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent, AIR};

#[cfg(test)]
pub(crate) use mw_mod_farm::host::empty_farm;

/// 农耕包在共享注册表里的内容声明，与服务端同一份。
fn registered() -> &'static dyn mw_packs::PackContent {
    crate::packs::registered::content(mw_mod_farm::MANIFEST.id)
}

/// 构建一个默认的农耕玩法包实例。
pub fn farm_pack() -> Box<dyn GameplayPack> {
    Box::new(FarmPack::new())
}

/// 可选农耕玩法包：以 `mw-mod-farm` 为唯一状态持有者，并同步 `base:crop_wheat_s1..s4` 方块阶段。
/// 规则在 `mw-farm-host`，这里只把它们落到单机世界、背包与掉落上。
pub struct FarmPack {
    host: FarmHost,
}

impl Default for FarmPack {
    fn default() -> Self {
        Self::new()
    }
}

impl FarmPack {
    /// 创建空的农耕玩法包，加载内置小麦品种表。
    pub fn new() -> Self {
        Self {
            host: FarmHost::new(),
        }
    }
}

impl GameplayPack for FarmPack {
    fn id(&self) -> &'static str {
        FARM_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::FARM_MANIFEST)
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registered().register_blocks(registry)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        registered().append_items(catalog)
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let bytes = store
            .read_state(FARM_PLOTS_DOMAIN)
            .map_err(|e| e.to_string())?;
        self.host.load(bytes.as_deref())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match store.write_state(FARM_PLOTS_DOMAIN, &self.host.save()) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{FARM_PLOTS_DOMAIN}：{e}")],
        }
    }

    fn step_ctx(
        &mut self,
        ctx: &mut PackContext<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> bool {
        step_frame(&mut self.host, ctx, events, time)
    }

    fn on_use_block(
        &mut self,
        pos: BlockPos,
        _normal: IVec3,
        ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        let Some(name) = ctx
            .world
            .block(pos)
            .and_then(|b| ctx.registry.def(b).map(|d| d.name.clone()))
        else {
            return InteractionOutcome::Ignored;
        };
        match use_kind(&name, ctx.held_key()) {
            Some(UseKind::Till) => {
                let Some(farmland) = ctx.registry.lookup(FARMLAND_BLOCK) else {
                    return InteractionOutcome::Ignored;
                };
                if !ctx.commit_block(pos, farmland) {
                    return InteractionOutcome::Ignored;
                }
                self.host.till(pos, ctx.now_ms);
                InteractionOutcome::Consumed
            }
            Some(UseKind::Plant) => {
                let above = pos.offset([0, 1, 0]);
                if ctx.world.block(above) != Some(AIR)
                    || !ctx.world.may_edit(above)
                    || !ctx.consume_held(1)
                {
                    return InteractionOutcome::Ignored;
                }
                if let Some(s1) = ctx.registry.lookup(CROP_STAGE_BLOCKS[0]) {
                    ctx.commit_block(above, s1);
                }
                self.host.plant_cell(pos, ctx.now_ms);
                refresh_cell(&mut self.host, ctx, pos);
                InteractionOutcome::Consumed
            }
            Some(UseKind::Harvest) => {
                let farm_pos = pos.offset([0, -1, 0]);
                if self.host.cell(farm_pos).is_some_and(|c| c.state.is_some())
                    && harvest_cell(&mut self.host, ctx, farm_pos)
                {
                    return InteractionOutcome::Consumed;
                }
                InteractionOutcome::Ignored
            }
            Some(UseKind::PlantSapling(sapling)) => {
                let above = pos.offset([0, 1, 0]);
                let Some(block) = ctx.registry.lookup(sapling) else {
                    return InteractionOutcome::Ignored;
                };
                if ctx.world.block(above) != Some(AIR)
                    || !ctx.world.may_edit(above)
                    || !ctx.consume_held(1)
                {
                    return InteractionOutcome::Ignored;
                }
                ctx.commit_block(above, block);
                self.host.plant_sapling(above, ctx.now_ms);
                InteractionOutcome::Consumed
            }
            Some(UseKind::Feed) => {
                let farm_pos = match crop_stage_of(&name) {
                    Some(_) => pos.offset([0, -1, 0]),
                    None => pos,
                };
                refresh_cell(&mut self.host, ctx, farm_pos);
                if !self.host.feed(farm_pos, ctx.now_ms) {
                    return InteractionOutcome::Ignored;
                }
                ctx.consume_held(1);
                refresh_cell(&mut self.host, ctx, farm_pos);
                InteractionOutcome::Consumed
            }
            None => InteractionOutcome::Ignored,
        }
    }

    fn on_break_block(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        let Some(name) = ctx.registry.def(block).map(|d| d.name.clone()) else {
            return InteractionOutcome::Ignored;
        };
        if let Some(stage) = crop_stage_of(&name) {
            let drops = self.host.break_crop(pos, stage, ctx.now_ms);
            let _ = ctx.drop_by_key(pos, PRODUCE_WHEAT, drops.produce);
            let _ = ctx.drop_by_key(pos, SEED_WHEAT, drops.seeds);
            return InteractionOutcome::Consumed;
        }
        if name == FARMLAND_BLOCK {
            if let Some(had_plant) = self.host.break_farmland(pos, ctx.now_ms) {
                let above = pos.offset([0, 1, 0]);
                let crop = ctx
                    .world
                    .block(above)
                    .and_then(|id| ctx.registry.def(id))
                    .and_then(|def| crop_stage_of(&def.name));
                if had_plant && crop.is_some() {
                    ctx.commit_block(above, AIR);
                    let _ = ctx.drop_by_key(above, SEED_WHEAT, 1);
                }
            }
            let _ = ctx.drop_by_key(pos, "dirt", 1);
            return InteractionOutcome::Consumed;
        }
        InteractionOutcome::Ignored
    }

    fn look_block(
        &self,
        pos: BlockPos,
        block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        let cell_pos = if block_id == FARMLAND_BLOCK {
            pos
        } else if crop_stage_of(block_id).is_some() {
            pos.offset([0, -1, 0])
        } else {
            return Vec::new();
        };
        self.host
            .cell(cell_pos)
            .map(|c| format_look(&c, block_id))
            .unwrap_or_default()
    }
}
