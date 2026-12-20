//! 农耕玩法包的单机适配器：耕地开垦、种植、收割与存档。
//! 成长、土壤和存档规则全部在 `mw-mod-farm`；这里只持有世界侧的读数与方块同步。

use crate::look_extra::LookLine;
use crate::pack::GameplayPack;
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::farm_data::{
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_ITEMS_JSON, FARM_PACK_ID, FARM_PLOTS_DOMAIN,
    FARM_RECIPES_JSON, PRODUCE_WHEAT, SEED_WHEAT, WHEAT_CROP_JSON, WOODEN_HOE,
};
use crate::packs::farm_ops::{
    cell_arg, crop_stage_of, format_look, harvest_cell, refresh_cell, step_frame, WaterBook,
};
use crate::packs::farm_save::{decode, encode};
use crate::packs::farm_site::{pos_of, SharedSite};
use glam::IVec3;
use mw_crops::CropTable;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_farm::{FarmModule, FarmSystem};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent, AIR,
};

/// 构建一个默认的农耕玩法包实例。
pub fn farm_pack() -> Box<dyn GameplayPack> {
    Box::new(FarmPack::new())
}

/// 可选农耕玩法包：以 `mw-mod-farm` 为唯一状态持有者，并同步 `base:crop_wheat_s1..s4` 方块阶段。
pub struct FarmPack {
    farm: FarmSystem,
    site: SharedSite,
    book: WaterBook,
}

impl Default for FarmPack {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn empty_farm(site: &SharedSite) -> FarmSystem {
    let crops = CropTable::from_json(WHEAT_CROP_JSON).expect("内置小麦作物表有效");
    FarmModule::system_with(0, crops).with_site(std::sync::Arc::new(site.clone()))
}

impl FarmPack {
    /// 创建空的农耕玩法包，加载内置小麦品种表。
    pub fn new() -> Self {
        let site = SharedSite::new();
        Self {
            farm: empty_farm(&site),
            site,
            book: WaterBook::default(),
        }
    }
    fn run(&mut self, now: u64, line: String) -> bool {
        self.farm.run(now, &line).is_ok()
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
        self.book = WaterBook::default();
        self.site.clear();
        let fresh = empty_farm(&self.site);
        let Some(bytes) = store
            .read_state(FARM_PLOTS_DOMAIN)
            .map_err(|e| e.to_string())?
        else {
            self.farm = fresh;
            return Ok(());
        };
        let (farm, cache) = decode(&bytes, &fresh)?;
        self.farm = farm;
        self.book.cache = cache;
        for pos in self.farm.cells() {
            self.book
                .dirty
                .insert(crate::packs::farm_site::block_of(pos).chunk());
        }
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match store.write_state(FARM_PLOTS_DOMAIN, &encode(&self.farm, &self.book.cache)) {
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
        step_frame(
            &mut self.farm,
            &self.site,
            &mut self.book,
            ctx,
            events,
            time,
        )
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
                self.book.cache.remove(&pos);
                self.site.forget(pos);
                let _ = self.run(ctx.now_ms, format!("untill {}", cell_arg(pos)));
                let _ = self.run(ctx.now_ms, format!("till {}", cell_arg(pos)));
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
            let arg = cell_arg(pos);
            let _ = self.run(ctx.now_ms, format!("clear {arg}"));
            let _ = self.run(ctx.now_ms, format!("plant {arg} base:crop_wheat"));
            refresh_cell(&mut self.farm, &self.site, &mut self.book, ctx, pos);
            return InteractionOutcome::Consumed;
        }
        if crop_stage_of(name).is_some() {
            let farm_pos = pos.offset([0, -1, 0]);
            if self
                .farm
                .cell_at(pos_of(farm_pos))
                .is_some_and(|c| c.state.is_some())
                && harvest_cell(&mut self.farm, &self.site, &mut self.book, ctx, farm_pos)
            {
                return InteractionOutcome::Consumed;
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
            let state = self.farm.cell_at(pos_of(farm_pos)).and_then(|c| c.state);
            if state.is_some() {
                let _ = self.run(ctx.now_ms, format!("clear {}", cell_arg(farm_pos)));
            }
            let mature = state == Some(mw_crops::PlotState::Mature) || stage == 4;
            if mature {
                let _ = ctx.drop_by_key(pos, PRODUCE_WHEAT, 2);
                let _ = ctx.drop_by_key(pos, SEED_WHEAT, 2);
            } else {
                let _ = ctx.drop_by_key(pos, SEED_WHEAT, 1);
            }
            return InteractionOutcome::Consumed;
        }
        if name == FARMLAND_BLOCK {
            if let Some(cell) = self.farm.cell_at(pos_of(pos)) {
                let above = pos.offset([0, 1, 0]);
                let crop = ctx
                    .world
                    .block(above)
                    .and_then(|id| ctx.registry.def(id))
                    .and_then(|def| crop_stage_of(&def.name));
                let _ = self.run(ctx.now_ms, format!("untill {}", cell_arg(pos)));
                self.book.cache.remove(&pos);
                self.site.forget(pos);
                if cell.state.is_some() && crop.is_some() {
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
        self.farm
            .cell_at(pos_of(cell_pos))
            .map(|c| format_look(&c, block_id))
            .unwrap_or_default()
    }
}
