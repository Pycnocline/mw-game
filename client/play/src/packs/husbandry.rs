//! 畜牧玩法包：饲槽喂养、生物绑定、离区时间戳追赶产出、繁殖出生新生物与存档。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::husbandry_data::{
    actor_regs, FODDER_ITEM, HUSBANDRY_DOMAIN, HUSBANDRY_ITEMS_JSON, HUSBANDRY_PACK_ID,
    HUSBANDRY_RECIPES_JSON, LEGACY_PENS_DOMAIN, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
use crate::packs::husbandry_host::{format_look_actor, format_look_block, CtxHost};
use glam::IVec3;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_husbandry::{HusbandryModule, HusbandrySystem, Pasture};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Registry, World, WorldEvent,
};
use std::collections::BTreeSet;

/// 构建一个默认的畜牧玩法包实例。
pub fn husbandry_pack() -> Box<dyn GameplayPack> {
    Box::new(HusbandryPack::new())
}

/// 可选畜牧玩法包：玩法状态全部在 `mw-mod-husbandry`，这里只做方块、物品与输入接线。
pub struct HusbandryPack {
    sys: HusbandrySystem,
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
            sys: HusbandryModule::system(0).expect("built-in husbandry rules are valid"),
            dirty_chunks: BTreeSet::new(),
        }
    }

    fn pasture(&mut self) -> &mut Pasture {
        self.sys.pasture_mut()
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
        let fresh = HusbandryModule::system(0).map_err(|e| format!("{e:?}"))?;
        self.sys = if let Some(bytes) = store
            .read_state(HUSBANDRY_DOMAIN)
            .map_err(|e| e.to_string())?
        {
            fresh.from_domain(&bytes)?
        } else if let Some(bytes) = store
            .read_state(LEGACY_PENS_DOMAIN)
            .map_err(|e| e.to_string())?
        {
            let mut sys = fresh;
            *sys.pasture_mut() = Pasture::from_legacy(&bytes)?;
            sys
        } else {
            fresh
        };
        self.dirty_chunks = self
            .sys
            .pasture()
            .pens()
            .keys()
            .map(|p| BlockPos::new(p[0], p[1], p[2]).chunk())
            .collect();
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        if let Err(e) = store.write_state(HUSBANDRY_DOMAIN, &self.sys.to_domain()) {
            return vec![format!("{HUSBANDRY_DOMAIN}：{e}")];
        }
        let _ = store.remove_state(LEGACY_PENS_DOMAIN);
        Vec::new()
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
        let now = ctx.now_ms;
        self.sys.pasture_mut().bind(now, &CtxHost(&mut *ctx));
        if time.to == time.from && self.dirty_chunks.is_empty() {
            return false;
        }
        let keys: Vec<[i32; 3]> = self
            .sys
            .pasture()
            .pens()
            .keys()
            .copied()
            .filter(|p| {
                let pos = BlockPos::new(p[0], p[1], p[2]);
                self.dirty_chunks.contains(&pos.chunk())
                    || (time.to > time.from && ctx.world.block(pos).is_some())
            })
            .collect();
        self.dirty_chunks.clear();
        for pos in keys {
            self.sys
                .pasture_mut()
                .advance_pen(pos, now, &mut CtxHost(&mut *ctx));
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
        let key = [pos.x, pos.y, pos.z];
        let now = ctx.now_ms;
        self.pasture().ensure(key);
        if ctx.held_key() == Some(FODDER_ITEM) && ctx.consume_held(1) {
            self.pasture().add_fodder(key, now, &mut CtxHost(&mut *ctx));
            return InteractionOutcome::Consumed;
        }
        if self.pasture().try_breed(key, now) {
            ctx.notice(crate::i18n::tr("play.husbandry.breed_started"));
            return InteractionOutcome::Consumed;
        }
        let taken = self.pasture().take_produced(key);
        if !taken.is_empty() {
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
        if let Some(entry) = self.pasture().remove([pos.x, pos.y, pos.z]) {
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
        format_look_block(self.sys.pasture(), pos, block_id)
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_actor(self.sys.pasture(), actor_id, kind_name)
    }
}
