//! 战斗玩法包：低光照刷怪、精英词缀、追击 AI、近战击杀掉落与状态存档。
//! 规则在 `mw_mod_combat::host`（与服务端共用），本包只把结果落到单机的世界、生物台账与掉落。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext, PackEvent};
use crate::packs::combat_data::{
    actor_regs, COMBAT_PACK_ID, COMBAT_STATE_DOMAIN, HOUND_KIND, HOUND_TAME_ITEM, MOB_KINDS,
};
use crate::packs::combat_hit::{finish_kill, flush_due_drops, handle_blasted, PendingDrop};
use crate::packs::combat_look::look_lines;
use crate::packs::combat_ops::{clear_around, step_mob_ai, try_spawn_mob, ActorBook};
use crate::packs::combat_sites;
use mw_combat::tools_hostile_fauna_later::HOUND_MIN_STAGE;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_combat::host::{
    is_current_layout, mob_steps, validate, Calm, CombatHost, Feed, Strike, MOB_STEP_MS,
};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_sandbox::opening::{CALM_ARCHER_PERCENT, CALM_MS, REVIVE_CLEAR_BLOCKS, REVIVE_SHELTER_MS};
use mw_world::{World, WorldEvent};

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
    pending_drops: Vec<PendingDrop>,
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
    /// 获取宿主可变引用并确保已装入存档。
    fn core_mut(&mut self, ctx: &mut PackContext<'_>) -> &mut CombatHost {
        self.core(ctx)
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
        flush_due_drops(&mut self.pending_drops, ctx);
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
                ctx.actors.hurt(actor_id);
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
        let now = ctx.now_ms;
        let held = ctx.held_key().map(str::to_owned);
        let attacker_pos_mm = ctx
            .player_pos
            .to_array()
            .map(|v| (v * 1_000.0).round() as i32);
        let sprinting = ctx.player_sprinting;
        self.core(ctx).player_struck(now, 0);
        let (strike, pushed) = self.core(ctx).melee_strike(
            now,
            actor_id,
            &rec.pose,
            held.as_deref(),
            attacker_pos_mm,
            sprinting,
        );
        match strike {
            Strike::Void | Strike::Immune => {}
            Strike::Hit => {
                ctx.actors.hurt(actor_id);
                if let Some(pose) = pushed {
                    ctx.actors.set_pose(actor_id, pose);
                }
            }
            Strike::Killed {
                loot,
                powder,
                affixes,
            } => {
                ctx.actors.hurt(actor_id);
                finish_kill(
                    actor_id,
                    &rec.pose,
                    loot,
                    powder,
                    affixes,
                    &mut self.pending_drops,
                    ctx,
                );
            }
        }
        InteractionOutcome::Consumed
    }

    fn on_event(&mut self, event: &PackEvent, ctx: &mut PackContext<'_>) {
        let (actor_id, damage, push, force) = match *event {
            PackEvent::Blasted {
                actor_id,
                damage,
                push,
                force,
            } => (actor_id, damage, push, force),
            PackEvent::PlayerRevived => {
                clear_around(ctx, REVIVE_CLEAR_BLOCKS);
                let now = ctx.now_ms;
                return self.core(ctx).player_revived(now, 0, REVIVE_SHELTER_MS);
            }
            PackEvent::EliteKilled { .. } => return,
            PackEvent::SirenSignal { pos, on } => {
                let now = ctx.now_ms;
                return self.core(ctx).siren_power(now, [pos.x, pos.y, pos.z], on);
            }
        };
        let mut host = std::mem::take(&mut self.host);
        if host.is_none() {
            let _ = self.core_mut(ctx);
            host = self.host.take();
        }
        if let Some(ref mut h) = host {
            handle_blasted(
                h,
                actor_id,
                damage,
                push,
                force,
                &mut self.pending_drops,
                ctx,
            );
        }
        self.host = host;
    }

    fn actor_down(&self, actor_id: u64, now_ms: u64) -> bool {
        self.host
            .as_ref()
            .and_then(|h| h.view().later.hounds.get(&actor_id))
            .is_some_and(|hound| hound.is_down(now_ms))
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        look_lines(self.host.as_ref(), actor_id, kind_name)
    }
}
