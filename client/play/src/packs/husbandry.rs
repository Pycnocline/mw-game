//! 畜牧玩法包：饲槽喂养、生物绑定、离区时间戳追赶产出、繁殖出生新生物与存档。

use super::husbandry_graze::Grazing;
use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::husbandry_data::{
    actor_regs, FODDER_ITEM, HUSBANDRY_DOMAIN, HUSBANDRY_PACK_ID, LEGACY_PENS_DOMAIN, TROUGH_BLOCK,
};
use crate::packs::husbandry_host::{format_look_actor, format_look_block, CtxHost};
use glam::IVec3;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_husbandry::host::{hunt_yield, HusbandryHost, TroughUse, RAW_MEAT_ITEM};
use mw_runtime::local::Interval;
use mw_runtime::Residency;
use mw_runtime::StateStore;
use mw_transport::{MOUNT_HOST_KIND, MOUNT_KIND, SADDLE_ITEM};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent};

/// 畜牧包在共享注册表里的内容声明，与服务端同一份。
fn registered() -> &'static dyn mw_packs::PackContent {
    crate::packs::registered::content(mw_mod_husbandry::MANIFEST.id)
}

/// 构建一个默认的畜牧玩法包实例。
pub fn husbandry_pack() -> Box<dyn GameplayPack> {
    Box::new(HusbandryPack::new())
}

/// 可选畜牧玩法包：玩法状态与规则都在 `mw-mod-husbandry` 的共享宿主，这里只做方块、物品与输入接线。
pub struct HusbandryPack {
    host: HusbandryHost,
    graze: Grazing,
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
            host: HusbandryHost::new(),
            graze: Grazing::default(),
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
        registered().register_blocks(registry)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        registered().append_items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let state = store
            .read_state(HUSBANDRY_DOMAIN)
            .map_err(|e| e.to_string())?;
        let legacy = if state.is_none() {
            store
                .read_state(LEGACY_PENS_DOMAIN)
                .map_err(|e| e.to_string())?
        } else {
            None
        };
        self.host.load(state.as_deref(), legacy.as_deref())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        if let Err(e) = store.write_state(HUSBANDRY_DOMAIN, &self.host.save()) {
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
        let now = ctx.now_ms;
        self.graze.step(ctx, time);
        self.host.step(now, events, time, &mut CtxHost(ctx))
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
        let used = if ctx.held_key() == Some(FODDER_ITEM) && ctx.consume_held(1) {
            self.host.feed(key, now, &mut CtxHost(&mut *ctx))
        } else {
            self.host.use_idle(key, now)
        };
        match used {
            TroughUse::Fed => InteractionOutcome::Consumed,
            TroughUse::Bred => {
                ctx.notice(crate::i18n::tr("play.husbandry.breed_started"));
                InteractionOutcome::Consumed
            }
            TroughUse::Took(items) => {
                for (item, n) in items {
                    let _ = ctx.drop_by_key(pos.offset([0, 1, 0]), &item, n);
                }
                InteractionOutcome::Consumed
            }
            TroughUse::Idle => InteractionOutcome::Handled,
        }
    }

    fn on_attack_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        let Some(meat) = ctx.actors.kind_name(rec.kind).and_then(hunt_yield) else {
            return InteractionOutcome::Ignored;
        };
        if self.host.penned(actor_id) {
            return InteractionOutcome::Ignored;
        }
        let [x, y, z] = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
        if ctx.drop_by_key(BlockPos::new(x, y, z), RAW_MEAT_ITEM, meat) {
            ctx.actors.remove(actor_id);
            self.graze.scare(rec.pose.pos_mm, ctx.now_ms);
        }
        InteractionOutcome::Consumed
    }

    fn on_use_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        // 手持鞍对野生奶畜：鞍扣一件，牲畜换成可以骑的坐骑。
        if ctx.held_key() != Some(SADDLE_ITEM) || self.host.penned(actor_id) {
            return InteractionOutcome::Ignored;
        }
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        if ctx.actors.kind_name(rec.kind) != Some(MOUNT_HOST_KIND) || !ctx.consume_held(1) {
            return InteractionOutcome::Ignored;
        }
        if ctx
            .actors
            .spawn_kind(MOUNT_KIND, rec.pose.pos_mm, Some(Residency::Persistent))
            .is_some()
        {
            ctx.actors.remove(actor_id);
        }
        InteractionOutcome::Consumed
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
        for (item, n) in self.host.break_trough([pos.x, pos.y, pos.z]) {
            let _ = ctx.drop_by_key(pos, &item, n);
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
        format_look_block(self.host.pasture(), pos, block_id)
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_actor(self.host.pasture(), actor_id, kind_name)
    }
}
