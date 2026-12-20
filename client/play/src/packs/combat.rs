//! 战斗玩法包：低光照刷怪、精英词缀、追击 AI、近战击杀掉落与状态存档。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::combat_data::{
    actor_regs, weapon_damage, BONE_ITEM, COMBAT_ITEMS_JSON, COMBAT_PACK_ID, COMBAT_RECIPES_JSON,
    COMBAT_STATE_DOMAIN, MOB_WANDERER_KIND,
};
use crate::packs::combat_ops::{default_mob_state, step_mob_ai, try_spawn_mob};
use crate::packs::combat_save::{decode_combat, encode_combat, CombatSaveData, MobState};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{BlockPos, World, WorldEvent};
use std::collections::BTreeMap;

/// 构建一个默认的战斗玩法包实例。
pub fn combat_pack() -> Box<dyn GameplayPack> {
    Box::new(CombatPack::new())
}

/// 可选战斗玩法包：维护敌怪生命与词缀，接入追击、近战与光照刷怪。
pub struct CombatPack {
    mobs: BTreeMap<u64, MobState>,
    spawn_counter: u64,
    last_spawn_ms: u64,
}

impl Default for CombatPack {
    fn default() -> Self {
        Self::new()
    }
}

impl CombatPack {
    /// 创建空的战斗玩法包。
    pub fn new() -> Self {
        Self {
            mobs: BTreeMap::new(),
            spawn_counter: 0,
            last_spawn_ms: 0,
        }
    }
}

impl GameplayPack for CombatPack {
    fn id(&self) -> &'static str {
        COMBAT_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::COMBAT_MANIFEST)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store
            .read_state(COMBAT_STATE_DOMAIN)
            .map_err(|e| e.to_string())?
        else {
            self.mobs.clear();
            self.spawn_counter = 0;
            self.last_spawn_ms = 0;
            return Ok(());
        };
        let data = decode_combat(&bytes)?;
        self.mobs = data.mobs;
        self.spawn_counter = data.spawn_counter;
        self.last_spawn_ms = data.last_spawn_ms;
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let bytes = encode_combat(&CombatSaveData {
            mobs: self.mobs.clone(),
            spawn_counter: self.spawn_counter,
            last_spawn_ms: self.last_spawn_ms,
        });
        match store.write_state(COMBAT_STATE_DOMAIN, &bytes) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{COMBAT_STATE_DOMAIN}：{e}")],
        }
    }

    fn step_ctx(
        &mut self,
        ctx: &mut PackContext<'_>,
        _events: &[WorldEvent],
        time: Interval,
    ) -> bool {
        let dt_ms = time.to.saturating_sub(time.from);
        try_spawn_mob(
            &mut self.mobs,
            &mut self.spawn_counter,
            &mut self.last_spawn_ms,
            ctx,
        );
        step_mob_ai(&mut self.mobs, dt_ms, ctx);
        dt_ms > 0
    }

    fn on_attack_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        if ctx.actors.kind_name(rec.kind) != Some(MOB_WANDERER_KIND) {
            return InteractionOutcome::Ignored;
        }
        let dmg = weapon_damage(ctx.held_key());
        let mob = self
            .mobs
            .entry(actor_id)
            .or_insert_with(|| default_mob_state(None));
        let killed = mob.fighter.second(dmg);
        if killed {
            let loot = if mob.elite.is_some() { 2 } else { 1 };
            self.mobs.remove(&actor_id);
            ctx.actors.remove(actor_id);
            let drop_pos = BlockPos::new(
                rec.pose.pos_mm[0].div_euclid(1_000),
                rec.pose.pos_mm[1].div_euclid(1_000),
                rec.pose.pos_mm[2].div_euclid(1_000),
            );
            let _ = ctx.drop_by_key(drop_pos, BONE_ITEM, loot);
        }
        InteractionOutcome::Consumed
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        if kind_name != MOB_WANDERER_KIND {
            return Vec::new();
        }
        match self.mobs.get(&actor_id) {
            Some(mob) => {
                let title = crate::i18n::tr(if mob.elite.is_some() {
                    "play.combat.elite_wanderer"
                } else {
                    "play.combat.wanderer"
                });
                let (hp_s, max_s) = (mob.fighter.hp.to_string(), mob.fighter.max_hp.to_string());
                vec![
                    LookLine::brief(title),
                    LookLine::brief(crate::i18n::tr_args(
                        "play.combat.hp",
                        &[("hp", &hp_s), ("max", &max_s)],
                    )),
                ]
            }
            None => vec![LookLine::brief(crate::i18n::tr("play.combat.wanderer"))],
        }
    }
}
