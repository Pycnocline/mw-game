//! 战斗玩法包：低光照刷怪、精英词缀、追击 AI、近战击杀掉落与状态存档。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::combat_data::{
    actor_regs, weapon_damage, BONE_ITEM, COMBAT_ITEMS_JSON, COMBAT_PACK_ID, COMBAT_RECIPES_JSON,
    COMBAT_STATE_DOMAIN, MOB_WANDERER_KIND,
};
use crate::packs::combat_ops::{adopt_default, step_mob_ai, try_spawn_mob};
use crate::packs::combat_save::{decode, encode, encode_stored, LegacyData, Stored};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_combat::CombatSystem;
use mw_runtime::local::Interval;
use mw_runtime::{StateStore, System};
use mw_world::{BlockPos, World, WorldEvent};

/// 构建一个默认的战斗玩法包实例。
pub fn combat_pack() -> Box<dyn GameplayPack> {
    Box::new(CombatPack::new())
}

/// 可选战斗玩法包：敌怪状态由 `mw-mod-combat` 持有，本包只做世界侧的刷怪、追击、掉落与读档接线。
///
/// 系统需要世界种子，读档时拿不到，所以存档内容先放在 `stored`，首次推进或交互时再装入。
#[derive(Default)]
pub struct CombatPack {
    sys: Option<CombatSystem>,
    stored: Option<Stored>,
}

impl CombatPack {
    /// 创建空的战斗玩法包。
    pub fn new() -> Self {
        Self::default()
    }

    /// 取系统；首次调用时装入存档内容。旧布局按生物编号到台账取种类与位置。
    fn core(&mut self, ctx: &mut PackContext<'_>) -> &mut CombatSystem {
        if self.sys.is_none() {
            let sys = self.build(ctx);
            self.sys = Some(sys);
        }
        self.sys.as_mut().expect("just installed")
    }

    fn build(&mut self, ctx: &mut PackContext<'_>) -> CombatSystem {
        let seed = ctx.seed as u64;
        let mut sys = CombatSystem::new(seed).expect("built-in mob table parses");
        let cmd = |sys: &mut CombatSystem, text: String| {
            if let Err(e) = sys.command(ctx.now_ms, text.as_bytes()) {
                eprintln!("combat system rejected command '{text}': {e}");
            }
        };
        match self.stored.take() {
            Some(Stored::Current(bytes)) => match sys.restore(2, &bytes) {
                Ok(restored) => return restored,
                Err(e) => eprintln!("combat state unreadable, starting empty: {e}"),
            },
            Some(Stored::Legacy(data)) => import_legacy(&mut sys, data, ctx, &cmd),
            None => {}
        }
        cmd(&mut sys, "mode regen_on_hit 1".into());
        sys
    }
}

/// 旧布局导入：台账里没有的编号丢弃（旧包本就如此清理），种类不是敌怪的编号不导入。
fn import_legacy(
    sys: &mut CombatSystem,
    data: LegacyData,
    ctx: &PackContext<'_>,
    cmd: &dyn Fn(&mut CombatSystem, String),
) {
    cmd(sys, "mode regen_on_hit 1".into());
    cmd(
        sys,
        format!("spawn_state {} {}", data.spawn_counter, data.last_spawn_ms),
    );
    for m in data.mobs {
        let Some(rec) = ctx.actors.record(m.id) else {
            continue;
        };
        if ctx.actors.kind_name(rec.kind) != Some(MOB_WANDERER_KIND) {
            eprintln!("combat record {} is not a hostile mob, not imported", m.id);
            continue;
        }
        let [x, y, z] = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
        let codes = if m.affixes.is_empty() {
            "-".to_owned()
        } else {
            m.affixes
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        let text = format!(
            "adopt {} {MOB_WANDERER_KIND} {x} {y} {z} {} {} {} {codes}",
            m.id, m.hp, m.max_hp, m.last_attack_ms
        );
        cmd(sys, text);
        // 旧档的再生由词缀推出；两者不符说明数据来源不明，不保留这只。
        let regen = sys.view().enemies.get(&m.id).map(|e| e.fighter.regen_per_s);
        if regen.is_some_and(|r| r != m.regen_per_s) {
            eprintln!(
                "combat record {} regen does not match its affixes, not imported",
                m.id
            );
            cmd(sys, format!("despawn {}", m.id));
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
        self.sys = None;
        self.stored = match store
            .read_state(COMBAT_STATE_DOMAIN)
            .map_err(|e| e.to_string())?
        {
            Some(bytes) => Some(decode(&bytes)?),
            None => None,
        };
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let bytes = match (&self.sys, &self.stored) {
            (Some(sys), _) => encode(sys),
            (None, Some(stored)) => match encode_stored(stored) {
                Some(bytes) => bytes,
                // 旧布局还没装入：留着旧域原样不动，不再写旧格式。
                None => return Vec::new(),
            },
            (None, None) => return Vec::new(),
        };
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
        let sys = self.core(ctx);
        try_spawn_mob(sys, ctx);
        step_mob_ai(sys, dt_ms, ctx);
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
        let now = ctx.now_ms;
        let sys = self.core(ctx);
        if !sys.view().enemies.contains_key(&actor_id) {
            adopt_default(sys, actor_id, &rec.pose, now);
        }
        let Some(elite) = sys.view().enemies.get(&actor_id).map(|e| e.elite.is_some()) else {
            return InteractionOutcome::Consumed;
        };
        if let Err(e) = sys.command(now, format!("hit {actor_id} {dmg}").as_bytes()) {
            eprintln!("combat system rejected attack: {e}");
            return InteractionOutcome::Consumed;
        }
        if !sys.view().enemies.contains_key(&actor_id) {
            let loot = if elite { 2 } else { 1 };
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
        match self
            .sys
            .as_ref()
            .and_then(|s| s.view().enemies.get(&actor_id))
        {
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
