//! 畜牧玩法包：饲槽喂养、生物绑定、离区时间戳追赶产出、繁殖出生新生物与存档。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::husbandry_data::{
    actor_regs, animal_defs, FODDER_ITEM, FODDER_UNIT_MICRO, HUSBANDRY_ITEMS_JSON,
    HUSBANDRY_PACK_ID, HUSBANDRY_PENS_DOMAIN, HUSBANDRY_RECIPES_JSON, PEN_CELLS, PEN_FENCE_BLOCK,
    TROUGH_BLOCK,
};
use crate::packs::husbandry_ops::{
    advance_pen, bind_nearby_actors, format_look_actor, format_look_block, try_breed,
};
use crate::packs::husbandry_save::{decode_pens, encode_pens, PenEntry};
use glam::IVec3;
use mw_husbandry::{AnimalDef, Pen, Trough};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Registry, World, WorldEvent,
};
use std::collections::{BTreeMap, BTreeSet};

/// 构建一个默认的畜牧玩法包实例。
pub fn husbandry_pack() -> Box<dyn GameplayPack> {
    Box::new(HusbandryPack::new())
}

/// 可选畜牧玩法包：维护饲槽畜栏、与持久生物台账同步并推进繁殖和产出。
pub struct HusbandryPack {
    defs: Vec<AnimalDef>,
    pens: BTreeMap<BlockPos, PenEntry>,
    dirty_chunks: BTreeSet<ChunkPos>,
}

impl Default for HusbandryPack {
    fn default() -> Self {
        Self::new()
    }
}

impl HusbandryPack {
    /// 创建空的畜牧玩法包。
    pub fn new() -> Self {
        Self {
            defs: animal_defs(),
            pens: BTreeMap::new(),
            dirty_chunks: BTreeSet::new(),
        }
    }

    fn new_entry() -> PenEntry {
        PenEntry {
            pen: Pen::new(PEN_CELLS),
            trough: Trough::default(),
            actors: BTreeSet::new(),
            produced: BTreeMap::new(),
        }
    }
}

impl GameplayPack for HusbandryPack {
    fn id(&self) -> &'static str {
        HUSBANDRY_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::HUSBANDRY_MANIFEST)
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        let mut trough = BlockDef::solid(TROUGH_BLOCK, 0);
        trough.usable = true;
        trough.break_ms = 600;
        registry.register(trough)?;
        let mut fence = BlockDef::solid(PEN_FENCE_BLOCK, 0);
        fence.opaque = false;
        fence.break_ms = 600;
        registry.register(fence)?;
        Ok(())
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(HUSBANDRY_ITEMS_JSON, HUSBANDRY_RECIPES_JSON)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store
            .read_state(HUSBANDRY_PENS_DOMAIN)
            .map_err(|e| e.to_string())?
        else {
            self.pens.clear();
            return Ok(());
        };
        self.pens = decode_pens(&bytes)?;
        self.dirty_chunks.clear();
        for &pos in self.pens.keys() {
            self.dirty_chunks.insert(pos.chunk());
        }
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match store.write_state(HUSBANDRY_PENS_DOMAIN, &encode_pens(&self.pens)) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{HUSBANDRY_PENS_DOMAIN}：{e}")],
        }
    }

    fn step_ctx(
        &mut self,
        ctx: &mut PackContext<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> bool {
        for ev in events {
            if let WorldEvent::ChunkLoaded(chunk) = *ev {
                self.dirty_chunks.insert(chunk);
            }
        }
        bind_nearby_actors(&mut self.pens, ctx);
        if time.to == time.from && self.dirty_chunks.is_empty() {
            return false;
        }
        let keys: Vec<BlockPos> = self
            .pens
            .keys()
            .copied()
            .filter(|p| {
                self.dirty_chunks.contains(&p.chunk())
                    || (time.to > time.from && ctx.world.block(*p).is_some())
            })
            .collect();
        self.dirty_chunks.clear();
        for pos in keys {
            if let Some(entry) = self.pens.get_mut(&pos) {
                advance_pen(&self.defs, pos, entry, ctx);
            }
        }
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
        if name != TROUGH_BLOCK {
            return InteractionOutcome::Ignored;
        }
        let entry = self.pens.entry(pos).or_insert_with(Self::new_entry);
        if ctx.held_key() == Some(FODDER_ITEM) && ctx.consume_held(1) {
            *entry.trough.0.entry(FODDER_ITEM.into()).or_default() += FODDER_UNIT_MICRO;
            try_breed(&self.defs, entry, ctx.now_ms);
            advance_pen(&self.defs, pos, entry, ctx);
            return InteractionOutcome::Consumed;
        }
        if try_breed(&self.defs, entry, ctx.now_ms) {
            ctx.notice(crate::i18n::tr("play.husbandry.breed_started"));
            return InteractionOutcome::Consumed;
        }
        if !entry.produced.is_empty() {
            let taken = std::mem::take(&mut entry.produced);
            for (item, n) in taken {
                let _ = ctx.drop_by_key(pos.offset([0, 1, 0]), &item, n);
            }
            return InteractionOutcome::Consumed;
        }
        InteractionOutcome::Handled
    }

    fn on_break_block(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        if ctx.registry.def(block).map(|d| d.name.as_str()) != Some(TROUGH_BLOCK) {
            return InteractionOutcome::Ignored;
        }
        if let Some(entry) = self.pens.remove(&pos) {
            for (item, n) in entry.produced {
                let _ = ctx.drop_by_key(pos, &item, n);
            }
        }
        let _ = ctx.drop_by_key(pos, "trough", 1);
        InteractionOutcome::Consumed
    }

    fn look_block(
        &self,
        pos: BlockPos,
        block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_block(&self.pens, pos, block_id)
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_actor(&self.pens, actor_id, kind_name)
    }
}
