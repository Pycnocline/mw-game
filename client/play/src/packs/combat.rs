//! 战斗玩法包：低光照刷怪、精英词缀、追击 AI、近战击杀掉落与状态存档。
//! 规则在 `mw_mod_combat::host`（与服务端共用），本包只把结果落到单机的世界、生物台账与掉落。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext, PackEvent};
use crate::packs::combat_data::{
    actor_regs, BONE_ITEM, COMBAT_PACK_ID, COMBAT_STATE_DOMAIN, HOUND_KIND, HOUND_TAME_ITEM,
    MOB_ARCHER_KIND, MOB_BLINKER_KIND, MOB_KINDS, MOB_SHOCKER_KIND, SHOCK_POWDER_ITEM,
};
use crate::packs::combat_ops::{step_mob_ai, try_spawn_mob, ActorBook};
use crate::packs::combat_sites;
use mw_combat::tools_hostile_fauna_later::HOUND_MIN_STAGE;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_combat::host::{
    is_current_layout, mob_steps, validate, weapon_damage, Calm, CombatHost, Feed, Strike,
    MOB_STEP_MS,
};
use mw_runtime::local::Interval;
use mw_runtime::{ActorPose, StateStore};
use mw_sandbox::opening::{CALM_ARCHER_PERCENT, CALM_MS, REVIVE_SHELTER_MS};
use mw_world::{BlockPos, World, WorldEvent};

/// 构建一个默认的战斗玩法包实例。
pub fn combat_pack() -> Box<dyn GameplayPack> {
    Box::new(CombatPack::new())
}

/// 可选战斗玩法包：敌怪状态由 `mw-mod-combat` 的宿主持有，本包只做世界侧的接线。
///
/// 宿主需要世界种子，读档时拿不到，所以存档字节先放在 `stored`，首次推进或交互时再装入。
#[derive(Default)]
pub struct CombatPack {
    host: Option<CombatHost>,
    stored: Option<Vec<u8>>,
}

impl CombatPack {
    /// 创建空的战斗玩法包。
    pub fn new() -> Self {
        Self::default()
    }

    /// 取宿主；首次调用时装入存档内容。旧布局按生物编号到台账取种类与位置。
    fn core(&mut self, ctx: &mut PackContext<'_>) -> &mut CombatHost {
        if self.host.is_none() {
            let bytes = self.stored.take();
            let opened = CombatHost::open(
                ctx.seed as u64,
                ctx.now_ms,
                bytes.as_deref(),
                &ActorBook(&ctx.actors),
            );
            let host = match opened {
                Ok((host, note)) => {
                    if let Some(note) = note {
                        eprintln!("{note}, starting empty");
                    }
                    host
                }
                Err(e) => {
                    eprintln!("combat state unreadable, starting empty: {e}");
                    CombatHost::new(ctx.seed as u64)
                }
            };
            self.host = Some(host);
            // 单机没有进度系统给阶段，工作犬从一开始就会出现（待接进度后改读真实阶段）。
            let host = self.host.as_mut().expect("just installed");
            host.set_stage(HOUND_MIN_STAGE);
            host.set_calm(Calm {
                until_ms: CALM_MS,
                archer_percent: CALM_ARCHER_PERCENT,
            });
        }
        self.host.as_mut().expect("just installed")
    }
}

impl CombatPack {
    /// 敌怪挨了 `damage` 点伤害；倒下时移除个体并留下战利品。
    fn hurt(&mut self, actor_id: u64, pose: &ActorPose, damage: u32, ctx: &mut PackContext<'_>) {
        let now = ctx.now_ms;
        let Strike::Killed {
            loot,
            powder,
            affixes,
        } = self.core(ctx).hurt(now, actor_id, pose, damage)
        else {
            return;
        };
        ctx.actors.remove(actor_id);
        let drop_pos = BlockPos::new(
            pose.pos_mm[0].div_euclid(1_000),
            pose.pos_mm[1].div_euclid(1_000),
            pose.pos_mm[2].div_euclid(1_000),
        );
        let _ = ctx.drop_by_key(drop_pos, BONE_ITEM, loot);
        let _ = ctx.drop_by_key(drop_pos, SHOCK_POWDER_ITEM, powder);
        if affixes > 0 {
            ctx.emit(PackEvent::EliteKilled {
                actor_id,
                affixes,
                pos: drop_pos,
                dist: mw_mod_economy::host::horizontal_blocks(pose.pos_mm.map(i64::from)),
            });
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
        crate::packs::registered::content(mw_mod_combat::MANIFEST.id).append_items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        self.host = None;
        self.stored = store
            .read_state(COMBAT_STATE_DOMAIN)
            .map_err(|e| e.to_string())?;
        // 壳层读不出（未知版本、截断）在读档时就报错，与旧行为一致。
        if let Some(bytes) = &self.stored {
            validate(bytes)?;
        }
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let bytes = match (&self.host, &self.stored) {
            (Some(host), _) => host.save(),
            // 还没装入就存档：当前布局原样写回；旧布局留着旧域不动，不再写旧格式。
            (None, Some(raw)) if is_current_layout(raw) => raw.clone(),
            _ => return Vec::new(),
        };
        match store.write_state(COMBAT_STATE_DOMAIN, &bytes) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{COMBAT_STATE_DOMAIN}：{e}")],
        }
    }

    fn step_ctx(
        &mut self,
        ctx: &mut PackContext<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> bool {
        let host = self.core(ctx);
        combat_sites::sync_sites(host, ctx, events);
        let now = ctx.now_ms;
        // 每一步都当成正好在那一刻发生，画面快慢不影响敌怪走多远、何时出手。
        for at in mob_steps(time.from, time.to) {
            ctx.now_ms = at;
            try_spawn_mob(host, ctx);
            step_mob_ai(host, MOB_STEP_MS, ctx);
            combat_sites::settle_sites(host, ctx);
        }
        ctx.now_ms = now;
        time.to > time.from
    }

    fn on_use_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let is_hound = ctx
            .actors
            .record(actor_id)
            .is_some_and(|r| ctx.actors.kind_name(r.kind) == Some(HOUND_KIND));
        let Some(held) = ctx.held_key().map(str::to_owned).filter(|_| is_hound) else {
            return InteractionOutcome::Ignored;
        };
        let now = ctx.now_ms;
        match self.core(ctx).feed_hound(now, actor_id, &held) {
            Feed::Void => return InteractionOutcome::Ignored,
            Feed::Reset => ctx.notice(crate::i18n::tr("play.combat.hound_refuses")),
            Feed::Progress(n) => {
                ctx.consume_held(1);
                ctx.notice(crate::i18n::tr_args(
                    "play.combat.hound_fed",
                    &[("n", &n.to_string())],
                ));
            }
            Feed::Tamed => {
                // 只有油脂会被吃掉；已驯服后再递别的东西不扣。
                if held == HOUND_TAME_ITEM {
                    ctx.consume_held(1);
                }
                ctx.notice(crate::i18n::tr("play.combat.hound_tamed"));
            }
        }
        InteractionOutcome::Consumed
    }

    fn on_attack_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        // 工作犬不会死亡，被打只倒下一分钟。
        if ctx.actors.kind_name(rec.kind) == Some(HOUND_KIND) {
            let now = ctx.now_ms;
            if self.core(ctx).hurt_hound(now, actor_id) {
                ctx.notice(crate::i18n::tr("play.combat.hound_down"));
            }
            return InteractionOutcome::Consumed;
        }
        if !ctx
            .actors
            .kind_name(rec.kind)
            .is_some_and(|k| MOB_KINDS.contains(&k))
        {
            return InteractionOutcome::Ignored;
        }
        let damage = weapon_damage(ctx.held_key());
        let now = ctx.now_ms;
        self.core(ctx).player_struck(now, 0);
        self.hurt(actor_id, &rec.pose, damage, ctx);
        InteractionOutcome::Consumed
    }

    fn on_event(&mut self, event: &PackEvent, ctx: &mut PackContext<'_>) {
        let (actor_id, damage) = match *event {
            PackEvent::Blasted { actor_id, damage } => (actor_id, damage),
            PackEvent::PlayerRevived => {
                let now = ctx.now_ms;
                return self.core(ctx).player_revived(now, 0, REVIVE_SHELTER_MS);
            }
            PackEvent::EliteKilled { .. } => return,
        };
        let Some(rec) = ctx.actors.record(actor_id) else {
            return;
        };
        let kind = ctx.actors.kind_name(rec.kind);
        if kind.is_some_and(|k| MOB_KINDS.contains(&k)) {
            self.hurt(actor_id, &rec.pose, damage, ctx);
        }
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        if kind_name == HOUND_KIND {
            let hound = self
                .host
                .as_ref()
                .and_then(|h| h.view().later.hounds.get(&actor_id));
            let state = match hound {
                Some(h) if h.tamed() => crate::i18n::tr("play.combat.hound_state_tamed"),
                Some(h) => crate::i18n::tr_args(
                    "play.combat.hound_state_wild",
                    &[("n", &h.feeds().to_string())],
                ),
                None => crate::i18n::tr("play.combat.hound_state_unknown"),
            };
            return vec![
                LookLine::brief(crate::i18n::tr("play.combat.hound")),
                LookLine::brief(state),
            ];
        }
        if !MOB_KINDS.contains(&kind_name) {
            return Vec::new();
        }
        match self
            .host
            .as_ref()
            .and_then(|h| h.view().enemies.get(&actor_id))
        {
            Some(mob) => {
                let title = crate::i18n::tr(match (kind_name, mob.elite.is_some()) {
                    (MOB_BLINKER_KIND, true) => "play.combat.elite_blinker",
                    (MOB_BLINKER_KIND, false) => "play.combat.blinker",
                    (MOB_SHOCKER_KIND, true) => "play.combat.elite_shocker",
                    (MOB_SHOCKER_KIND, false) => "play.combat.shocker",
                    (MOB_ARCHER_KIND, true) => "play.combat.elite_archer",
                    (MOB_ARCHER_KIND, false) => "play.combat.archer",
                    (_, true) => "play.combat.elite_wanderer",
                    (_, false) => "play.combat.wanderer",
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
