//! 模拟线程每刻推进战斗：按世界毫秒时钟刷怪、追击，并记下敌怪对玩家的命中。

use super::ground::ServerGround;
use super::CombatServer;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::Wildlife;
use anyhow::{Context, Result};
use mw_mod_combat::host::{
    count_mobs_within_cap, sky_penalty, MobCandidate, Target, MAX_HOSTILE_MOBS, MOB_KINDS,
};
use mw_mod_player::Mode;
use mw_session::PlayerId;
use std::collections::BTreeSet;

/// 站立眼高，与单机玩家配置一致。
const EYE_HEIGHT: f32 = 1.62;

/// 敌怪对玩家的一次命中。伤害已按精英词缀与护甲结算，玩家体征接线按它扣血。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct MobHit {
    /// 世界毫秒时钟上的命中时刻。
    pub at_ms: u64,
    /// 出手的敌怪编号，体征的伤害来源取它。
    pub mob: u64,
    /// 被打的玩家。
    pub player: PlayerId,
    /// 应扣的生命。
    pub damage: u32,
}

impl AuthorityState {
    /// 把战斗推进到世界时钟。没有接线或没有在线玩家时只更新时钟。
    pub(in crate::authority) fn step_combat(&mut self) -> Result<()> {
        if self.combat.is_none() {
            return Ok(());
        }
        let now = self.world.now_ms();
        let sim = self.sim_range();
        // 敌怪只在主维度；别的维度的玩家不是目标。
        let players: Vec<_> = self
            .online_positions()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim.is_main())
            .collect();
        let passive: BTreeSet<PlayerId> = players
            .iter()
            .map(|&(id, _)| id)
            .filter(|id| {
                self.players
                    .state
                    .core(id.0)
                    .is_some_and(|c| c.mode == Mode::Creative)
            })
            .collect();
        let sites = self.factory.as_ref().and_then(|f| f.state().sites.as_ref());
        let quiet = sites.map(|s| mw_packs::quiet_zones(s.sim()));
        let Some(combat) = self.combat.as_mut() else {
            return Ok(());
        };
        combat.passive = passive;
        combat.host.set_quiet_zones(quiet.unwrap_or_default());
        let (_, snap) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let view = self.wildlife.environment().view(&combat.weather);
        advance_in(
            combat,
            &mut self.wildlife,
            snap,
            sky_penalty(view.sky_light_penalty, view.is_night),
            &players,
            now,
            sim.as_ref(),
        );
        let killed = combat.sync_and_settle(snap, &self.chunk_revs, &players, now);
        let edits = combat.sites.take_broken();
        for id in killed {
            self.wildlife.despawn(id);
        }
        self.land_block_edits(edits);
        let told = self.combat.as_mut().map(|c| std::mem::take(&mut c.told));
        for (player, text) in told.unwrap_or_default() {
            let _ = self.chat.tell(player, text);
        }
        Ok(())
    }

    /// 取走自上次以来敌怪对玩家的命中，按发生顺序。
    ///
    /// 这是战斗对玩家体征的唯一出口：战斗宿主只记录命中，不改体征。玩家体征与死亡的接线每刻
    /// 调用它，对每条命中按 `player` 与 `damage` 走自己的受伤流程（伤害来源取 `mob`）。
    /// 没有人消费时队列最多保留 256 条，超出丢最旧的。
    pub(in crate::authority) fn take_mob_hits(&mut self) -> Vec<MobHit> {
        self.combat
            .as_mut()
            .map_or_else(Vec::new, CombatServer::take_hits)
    }
}

fn pose_in_sim(sim: Option<&mw_world::sim_range::SimRange>, pose: &mw_runtime::ActorPose) -> bool {
    sim.is_none_or(|range| {
        let c = pose.chunk();
        range.contains_arr([c.x, c.y, c.z])
    })
}

/// 战斗推进的本体：只依赖宿主给出的读数，便于不起整个服务端就测试。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn advance(
    combat: &mut CombatServer,
    wildlife: &mut Wildlife,
    terrain: &TerrainSnapshot,
    penalty: u8,
    players: &[(PlayerId, [f32; 3])],
    now: u64,
) {
    advance_in(combat, wildlife, terrain, penalty, players, now, None);
}

/// 带模拟距离过滤的战斗推进：超距敌怪保持可见并暂停追击、攻击与闲逛，仅在范围内刷怪。
pub(super) fn advance_in(
    combat: &mut CombatServer,
    wildlife: &mut Wildlife,
    terrain: &TerrainSnapshot,
    penalty: u8,
    players: &[(PlayerId, [f32; 3])],
    now: u64,
    sim: Option<&mw_world::sim_range::SimRange>,
) {
    let dt = now.saturating_sub(combat.last_ms);
    combat.last_ms = now;
    if players.is_empty() {
        combat.host.sync_gone(now, &wildlife.live_ids());
        let ground = ServerGround {
            terrain,
            flags: &combat.flags,
            penalty,
        };
        let mobs: Vec<_> = wildlife
            .active_of_any(&MOB_KINDS)
            .into_iter()
            .filter(|(_, pose)| pose_in_sim(sim, pose))
            .collect();
        for (id, pose) in combat.host.step_knockback(now, &mobs, &ground) {
            wildlife.set_pose(id, pose);
        }
        return;
    }
    let ground = ServerGround {
        terrain,
        flags: &combat.flags,
        penalty,
    };
    // 刷怪对象按序号在在线玩家里轮流，只有一名玩家时与单机一致。
    // 名额只统计本轮目标玩家 64 格内的活跃敌怪；已满的玩家跳过，避免堵住远处玩家。
    let active_mobs = wildlife.active_of_any(&MOB_KINDS);
    let feet_mm = |f: [f32; 3]| f.map(|v| (f64::from(v) * 1_000.0).round() as i64);
    let n = players.len();
    let start = combat.host.view().spawn_counter as usize % n;
    for offset in 0..n {
        let turn = (start + offset) % n;
        let near = count_mobs_within_cap(&active_mobs, feet_mm(players[turn].1));
        if near >= MAX_HOSTILE_MOBS {
            continue;
        }
        let feet = players[turn].1.map(f64::from);
        if let Some(plan) = combat.host.plan_spawn(now, near, feet, &ground) {
            let [x, y, z] = plan.feet;
            let spawn_chunk = mw_world::BlockPos::new(x, y, z).chunk();
            if sim.is_none_or(|range| range.contains(spawn_chunk)) {
                let pos_mm = [x * 1_000 + 500, y * 1_000, z * 1_000 + 500];
                let id = wildlife.spawn_with(plan.kind, pos_mm, plan.residency);
                combat.host.finish_spawn(&plan, id, now);
            }
        }
        break;
    }
    combat.host.sync_gone(now, &wildlife.live_ids());
    // 创造模式的玩家不是目标：敌怪不会锁定或追赶。
    let targets: Vec<Target> = players
        .iter()
        .filter(|(id, _)| !combat.passive.contains(id))
        .map(|&(id, f)| Target {
            key: id.0,
            pos_mm: [(f[0] * 1_000.0) as i64, (f[2] * 1_000.0) as i64],
            eye_y_mm: ((f[1] + EYE_HEIGHT) * 1_000.0) as i64,
        })
        .collect();
    let mobs: Vec<_> = wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .filter(|(_, pose)| pose_in_sim(sim, pose))
        .collect();
    let out = combat.host.step_ai(now, dt, &mobs, &targets, &ground);
    for id in out.frozen.into_iter().chain(out.idle) {
        wildlife.freeze(id);
    }
    for (id, pose) in out.strolls.into_iter().chain(out.poses) {
        wildlife.set_pose(id, pose);
    }
    combat.sites.note_broken(&out.broken);
    // 自爆的震荡者从生物台账拿掉；被震开的生物位姿已在 poses 里。
    for burst in out.bursts {
        wildlife.despawn(burst.mob);
    }
    let player_positions: Vec<[i64; 3]> = players.iter().map(|&(_, f)| feet_mm(f)).collect();
    let candidates: Vec<MobCandidate> = wildlife
        .active_records_of_any(&MOB_KINDS)
        .into_iter()
        .map(|r| MobCandidate {
            id: r.id,
            pose: r.pose,
            residency: r.residency,
        })
        .collect();
    let far = combat
        .host
        .step_despawn(now, &candidates, &player_positions);
    if !far.is_empty() {
        for id in far {
            wildlife.despawn(id);
        }
        combat.host.sync_gone(now, &wildlife.live_ids());
    }
    let told = super::hound::advance(
        (&mut combat.host, &mut combat.owners),
        wildlife,
        &ground,
        players,
        (now, dt),
        sim,
    );
    combat.told.extend(told);
    for hit in out.hits {
        combat.push_hit(MobHit {
            at_ms: now,
            mob: hit.mob,
            player: PlayerId(hit.player),
            damage: hit.damage,
        });
    }
}
