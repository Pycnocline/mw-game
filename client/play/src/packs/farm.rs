//! 农耕玩法包：耕地开垦、种植、灌溉判定、离区时间戳追赶生长、收割与存档。

use crate::look_extra::LookLine;
use crate::pack::GameplayPack;
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::farm_data::{
    source_changed, water_changes, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_ITEMS_JSON,
    FARM_PACK_ID, FARM_PLOTS_DOMAIN, FARM_RECIPES_JSON, PRODUCE_WHEAT, SEED_WHEAT, WHEAT_CROP_JSON,
    WOODEN_HOE,
};
use crate::packs::farm_ops::{
    advance_cell, crop_stage_of, format_look, harvest_cell, interact_cell,
};
use crate::packs::farm_save::{decode_plots, encode_plots, PlotCell};
use glam::IVec3;
use mw_crops::{CropTable, Plot, PlotState, Soil, WILD_TRAITS};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Registry, World, WorldEvent,
    AIR,
};
use std::collections::{BTreeMap, BTreeSet};

/// 构建一个默认的农耕玩法包实例。
pub fn farm_pack() -> Box<dyn GameplayPack> {
    Box::new(FarmPack::new())
}

/// 可选农耕玩法包：维护 `Plot` 与 `Soil` 映射并同步 `base:crop_wheat_s1..s4` 方块阶段。
pub struct FarmPack {
    crops: CropTable,
    cells: BTreeMap<BlockPos, PlotCell>,
    dirty_chunks: BTreeSet<ChunkPos>,
}

impl Default for FarmPack {
    fn default() -> Self {
        Self::new()
    }
}

impl FarmPack {
    /// 创建空的农耕玩法包，加载内置小麦品种表。
    pub fn new() -> Self {
        let crops = CropTable::from_json(WHEAT_CROP_JSON).expect("内置小麦作物表有效");
        Self {
            crops,
            cells: BTreeMap::new(),
            dirty_chunks: BTreeSet::new(),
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
        let mut farmland = BlockDef::solid(FARMLAND_BLOCK, 0);
        farmland.usable = true;
        farmland.break_ms = 600;
        registry.register(farmland)?;
        for name in CROP_STAGE_BLOCKS {
            let mut crop = BlockDef::solid(name, 0);
            crop.solid = false;
            crop.opaque = false;
            crop.waving = true;
            crop.usable = true;
            crop.break_ms = 0;
            registry.register(crop)?;
        }
        Ok(())
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(FARM_ITEMS_JSON, FARM_RECIPES_JSON)
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store
            .read_state(FARM_PLOTS_DOMAIN)
            .map_err(|e| e.to_string())?
        else {
            self.cells.clear();
            self.dirty_chunks.clear();
            return Ok(());
        };
        self.cells = decode_plots(&bytes)?;
        self.dirty_chunks.clear();
        for &pos in self.cells.keys() {
            self.dirty_chunks.insert(pos.chunk());
        }
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match store.write_state(FARM_PLOTS_DOMAIN, &encode_plots(&self.cells)) {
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
        let changes = water_changes(ctx.world, ctx.registry, events, &mut self.dirty_chunks);
        if time.to == time.from && self.dirty_chunks.is_empty() {
            return false;
        }
        for (&pos, cell) in &mut self.cells {
            let refresh = source_changed(pos, &self.dirty_chunks);
            if time.to > time.from || refresh {
                advance_cell(
                    &self.crops,
                    cell,
                    pos,
                    ctx,
                    time,
                    refresh.then_some(&changes),
                );
            }
        }
        self.dirty_chunks.clear();
        true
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
            .and_then(|b| ctx.registry.def(b).map(|d| d.name.as_str()))
        else {
            return InteractionOutcome::Ignored;
        };
        if matches!(name, "base:dirt" | "base:grass") && ctx.held_key() == Some(WOODEN_HOE) {
            if let Some(farmland) = ctx.registry.lookup(FARMLAND_BLOCK) {
                ctx.world.set_block(pos, farmland);
                self.cells.insert(
                    pos,
                    PlotCell {
                        soil: Soil { nutrient: 100 },
                        plot: None,
                        water: None,
                    },
                );
                return InteractionOutcome::Consumed;
            }
        }
        if name == FARMLAND_BLOCK && ctx.held_key() == Some(SEED_WHEAT) {
            let above = pos.offset([0, 1, 0]);
            if ctx.world.block(above) != Some(AIR) || !ctx.consume_held(1) {
                return InteractionOutcome::Ignored;
            }
            if let Some(s1) = ctx.registry.lookup(CROP_STAGE_BLOCKS[0]) {
                ctx.world.set_block(above, s1);
            }
            let cell = self.cells.entry(pos).or_insert_with(|| PlotCell {
                soil: Soil { nutrient: 100 },
                plot: None,
                water: None,
            });
            cell.plot = Some(Plot::plant(0, WILD_TRAITS, ctx.now_ms));
            interact_cell(&self.crops, cell, pos, ctx);
            return InteractionOutcome::Consumed;
        }
        if crop_stage_of(name).is_some() {
            let farm_pos = pos.offset([0, -1, 0]);
            if let Some(cell) = self.cells.get_mut(&farm_pos) {
                if harvest_cell(&self.crops, cell, farm_pos, ctx) {
                    return InteractionOutcome::Consumed;
                }
            }
        }
        InteractionOutcome::Ignored
    }

    fn on_break_block(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        let Some(name) = ctx.registry.def(block).map(|d| d.name.as_str()) else {
            return InteractionOutcome::Ignored;
        };
        if let Some(stage) = crop_stage_of(name) {
            let farm_pos = pos.offset([0, -1, 0]);
            let mature = self
                .cells
                .get_mut(&farm_pos)
                .and_then(|c| c.plot.take())
                .is_some_and(|p| matches!(p.state(), PlotState::Mature))
                || stage == 4;
            if mature {
                let _ = ctx.drop_by_key(pos, PRODUCE_WHEAT, 2);
                let _ = ctx.drop_by_key(pos, SEED_WHEAT, 2);
            } else {
                let _ = ctx.drop_by_key(pos, SEED_WHEAT, 1);
            }
            return InteractionOutcome::Consumed;
        }
        if name == FARMLAND_BLOCK {
            if let Some(cell) = self.cells.remove(&pos) {
                let above = pos.offset([0, 1, 0]);
                let crop = ctx
                    .world
                    .block(above)
                    .and_then(|id| ctx.registry.def(id))
                    .and_then(|def| crop_stage_of(&def.name));
                if cell.plot.is_some() && crop.is_some() {
                    ctx.world.set_block(above, AIR);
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
        self.cells
            .get(&cell_pos)
            .map(|c| format_look(c, block_id))
            .unwrap_or_default()
    }
}
