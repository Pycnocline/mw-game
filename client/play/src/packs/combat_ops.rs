//! 战斗包与单机世界的读数适配：地面、台账与玩家位置换成宿主规则要的形状。
//! 刷怪、追击与伤害公式都在 `mw_mod_combat::host`，这里不含规则。

use crate::survival::Mode;
use crate::PackContext;
use mw_mod_combat::host::{
    sky_penalty, ActorInfo, ActorLookup, Cell, CombatHost, Compass, Ground, Target, HOUND_KIND,
    MOB_KINDS, MOB_STEP_MS,
};
use mw_runtime::ActorPose;
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World};
use std::collections::BTreeSet;

// 画面按这个步长补间，两边必须相同。
const _: () = assert!(MOB_STEP_MS == crate::actor_glide::STEP_MS);

/// 单机只有一名玩家，玩家键恒为 0。
const PLAYER_KEY: u64 = 0;

/// 单机世界的地面读数：方块取世界，光照取天光扣天气后与方块光取大。
pub(crate) struct WorldGround<'a> {
    pub world: &'a World,
    pub registry: &'a Registry,
    pub env: &'a EnvironmentView,
}

impl Ground for WorldGround<'_> {
    fn cell(&self, p: [i32; 3]) -> Option<Cell> {
        let b = self.world.block(BlockPos::new(p[0], p[1], p[2]))?;
        Some(Cell {
            solid: self.registry.is_solid(b),
            liquid: self.registry.is_liquid(b),
        })
    }

    fn light(&self, p: [i32; 3]) -> u8 {
        let at = BlockPos::new(p[0], p[1], p[2]);
        let l = self.world.light_or_sky(at, self.registry);
        l.sky
            .saturating_sub(sky_penalty(self.env.sky_light_penalty, self.env.is_night))
            .max(l.block)
    }

    fn cavern(&self, feet: [i32; 3]) -> bool {
        let at = |dy| BlockPos::new(feet[0], feet[1] + dy, feet[2]);
        if self.world.light(at(0)).sky != 0 {
            return false;
        }
        let natural = |b| self.registry.def(b).is_some_and(|d| natural_rock(&d.name));
        // 头顶第一块实心方块也要是原生岩石：玩家自己盖的屋子、矿道里的木顶不算洞穴。
        let roof = (2..2 + CAVE_ROOF_REACH)
            .filter_map(|dy| self.world.block(at(dy)))
            .find(|&b| self.registry.is_solid(b));
        roof.is_some_and(natural) && self.world.block(at(-1)).is_some_and(natural)
    }
}

/// 找洞顶时最多往上看的格数，裂谷比这更高时按露天处理。
const CAVE_ROOF_REACH: i32 = 24;

/// 洞穴的原生岩石与嵌在其中的矿石。
fn natural_rock(name: &str) -> bool {
    matches!(
        name,
        "base:stone" | "base:deep_stone" | "base:limestone" | "base:sandstone" | "base:moss_stone"
    ) || name == "base:cave_moss"
        || name.starts_with("base:ore_")
}

/// 生物台账里的敌怪概况，导入旧存档用。
pub(crate) struct ActorBook<'a, 'b>(pub &'a crate::actor_host::ActorHost<'b>);

impl ActorLookup for ActorBook<'_, '_> {
    fn actor(&self, id: u64) -> Option<ActorInfo> {
        let rec = self.0.record(id)?;
        Some(ActorInfo {
            is_mob: self
                .0
                .kind_name(rec.kind)
                .is_some_and(|k| MOB_KINDS.contains(&k)),
            pos_mm: rec.pose.pos_mm,
        })
    }
}

/// 在世的敌怪（活跃的，带位姿）。
pub(crate) fn active_mobs(ctx: &PackContext<'_>) -> Vec<(u64, ActorPose)> {
    ctx.actors
        .active()
        .filter(|r| {
            ctx.actors
                .kind_name(r.kind)
                .is_some_and(|k| MOB_KINDS.contains(&k))
        })
        .map(|r| (r.id, r.pose))
        .collect()
}

/// 让玩家身边 `blocks` 格内的敌怪消失，不掉东西、不算击倒；停放着还没醒的也算。工作犬不动。
pub(crate) fn clear_around(ctx: &mut PackContext<'_>, blocks: f32) {
    let me = ctx.player_pos;
    let near = |pose: &ActorPose| {
        let [x, y, z] = pose.pos_mm.map(|v| v as f32 / 1_000.0);
        (glam::Vec3::new(x, y, z).as_dvec3() - me).length() < f64::from(blocks)
    };
    let all = ctx.actors.active().chain(ctx.actors.parked());
    let gone: Vec<u64> = all
        .filter(|r| near(&r.pose))
        .filter(|r| {
            let kind = ctx.actors.kind_name(r.kind);
            kind.is_some_and(|k| MOB_KINDS.contains(&k))
        })
        .map(|r| r.id)
        .collect();
    for id in gone {
        ctx.actors.remove(id);
    }
}

fn pose_in_sim(sim: Option<&mw_world::sim_range::SimRange>, pose: &ActorPose) -> bool {
    sim.is_none_or(|range| {
        let c = pose.chunk();
        range.contains(mw_world::ChunkPos::new(c.x, c.y, c.z))
    })
}

/// 在世的工作犬（活跃的，带位姿）。
fn active_hounds(ctx: &PackContext<'_>) -> Vec<(u64, ActorPose)> {
    ctx.actors
        .active()
        .filter(|r| {
            ctx.actors.kind_name(r.kind) == Some(HOUND_KIND) && pose_in_sim(ctx.sim_range, &r.pose)
        })
        .map(|r| (r.id, r.pose))
        .collect()
}

fn compass_key(c: Compass) -> &'static str {
    match c {
        Compass::N => "play.combat.dir_n",
        Compass::NE => "play.combat.dir_ne",
        Compass::E => "play.combat.dir_e",
        Compass::SE => "play.combat.dir_se",
        Compass::S => "play.combat.dir_s",
        Compass::SW => "play.combat.dir_sw",
        Compass::W => "play.combat.dir_w",
        Compass::NW => "play.combat.dir_nw",
    }
}

/// 工作犬：跟随玩家、吠叫提示敌人方位；宿主算决定，这里落实位姿与提示。
fn step_hounds(host: &mut CombatHost, dt_ms: u64, ctx: &mut PackContext<'_>) {
    let hounds = active_hounds(ctx);
    if hounds.is_empty() {
        return;
    }
    let ground = WorldGround {
        world: ctx.world,
        registry: ctx.registry,
        env: ctx.env,
    };
    let p = ctx.player_pos;
    let owner = [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32];
    let out = host.step_hounds(ctx.now_ms, dt_ms, &hounds, owner, &ground);
    for (id, pose) in out.poses {
        ctx.actors.set_pose(id, pose);
    }
    for b in out.barks {
        let dir = crate::i18n::tr(compass_key(b.bark.direction));
        ctx.notice(crate::i18n::tr_args(
            "play.combat.hound_bark",
            &[("dir", &dir)],
        ));
    }
}

/// 刷怪：宿主选落点，这里只负责在台账里生成并回报；名额只统计玩家 64 格内的活跃敌怪。
pub(crate) fn try_spawn_mob(host: &mut CombatHost, ctx: &mut PackContext<'_>) {
    let ground = WorldGround {
        world: ctx.world,
        registry: ctx.registry,
        env: ctx.env,
    };
    let p = ctx.player_pos;
    let feet = p.to_array();
    let near = super::combat_despawn::near_mob_count(&active_mobs(ctx), p);
    host.set_quiet_zones(ctx.quiet.to_vec());
    let Some(plan) = host.plan_spawn(ctx.now_ms, near, feet, &ground) else {
        return;
    };
    let [x, y, z] = plan.feet;
    let pos_mm = [x * 1_000 + 500, y * 1_000, z * 1_000 + 500];
    let spawn_chunk = BlockPos::new(x, y, z).chunk();
    if ctx
        .sim_range
        .is_some_and(|range| !range.contains(spawn_chunk))
    {
        return;
    }
    let spawned = ctx
        .actors
        .spawn_kind(plan.kind, pos_mm, Some(plan.residency));
    if let Some(id) = spawned {
        // 台账的时钟已走到帧末，不能拿它当出生时刻。定在下一步过后转第一次身，不与行动时刻相撞。
        let turn = ctx.now_ms + MOB_STEP_MS * 3 / 2;
        ctx.actors.set_next_turn_ms(id, turn);
    }
    host.finish_spawn(&plan, spawned, ctx.now_ms);
}

/// 追击与近战：清理已不在世的记录，宿主算决定，这里落实位姿与玩家伤害。
pub(crate) fn step_mob_ai(host: &mut CombatHost, dt_ms: u64, ctx: &mut PackContext<'_>) {
    let live: BTreeSet<u64> = ctx
        .actors
        .active()
        .chain(ctx.actors.parked())
        .map(|r| r.id)
        .collect();
    host.sync_gone(ctx.now_ms, &live);
    let mobs: Vec<(u64, ActorPose)> = active_mobs(ctx)
        .into_iter()
        .filter(|(_, pose)| pose_in_sim(ctx.sim_range, pose))
        .collect();
    let me = Target {
        key: PLAYER_KEY,
        pos_mm: [
            (ctx.player_pos.x * 1_000.0) as i64,
            (ctx.player_pos.z * 1_000.0) as i64,
        ],
        eye_y_mm: (ctx.player_eye.y * 1_000.0) as i64,
    };
    let ground = WorldGround {
        world: ctx.world,
        registry: ctx.registry,
        env: ctx.env,
    };
    // 创造模式的玩家不是目标：敌怪不会锁定或追赶。
    let targets: &[Target] = if ctx.mode == Mode::Creative {
        &[]
    } else {
        &[me]
    };
    let out = host.step_ai(ctx.now_ms, dt_ms, &mobs, targets, &ground);
    for id in out.frozen.into_iter().chain(out.idle) {
        ctx.actors.set_next_turn_ms(id, u64::MAX);
    }
    for (id, pose) in out.strolls.into_iter().chain(out.poses) {
        ctx.actors.set_pose(id, pose);
    }
    for hit in out.hits {
        ctx.damage_player(DamageSource::Mob(hit.mob as u32), hit.damage);
        ctx.actors.strike(hit.mob);
    }
    // 自爆的震荡者从台账里拿掉；被震开的生物位姿已在 poses 里。
    for burst in out.bursts {
        ctx.actors.remove(burst.mob);
    }
    super::combat_despawn::despawn_far_mobs(host, ctx);
    super::combat_sites::clear_broken(ctx, &out.broken);
    step_hounds(host, dt_ms, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, Chunk, ChunkPos};

    /// 刚装入、光照还没算的区块里，白天露天的地面不能当成暗处刷怪。
    #[test]
    fn open_ground_is_bright_by_day_before_chunk_light_is_ready() {
        let registry = Registry::new();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(BlockId(0)));
        let env = EnvironmentView {
            sim_ms: 0,
            day_index: 0,
            phase_ms: 0,
            day_length_ms: 1,
            is_night: false,
            weather: String::new(),
            sky_light_penalty: 0,
            allow_sleep: false,
            precipitation: 0,
            wetness: 0,
            thunder: false,
        };
        let ground = WorldGround {
            world: &world,
            registry: &registry,
            env: &env,
        };
        assert_eq!(ground.light([5, 3, 5]), 15);
    }
}
