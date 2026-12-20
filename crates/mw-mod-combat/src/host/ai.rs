//! 敌怪追击与近战：只算决定，不碰世界。宿主把位姿与玩家伤害落实到自己的世界。

use super::data::{
    BASE_MOB_DAMAGE, MOB_AGGRO_RADIUS_MM, MOB_ATTACK_COOLDOWN_MS, MOB_ATTACK_RADIUS_MM,
    MOB_CHASE_SPEED_MM_S,
};
use super::driver::CombatHost;
use super::ground::{standable_feet, Ground};
use mw_combat::{resolve, Elite, NoArmor};
use mw_runtime::ActorPose;

/// 一名可被追击的玩家，水平位置以毫米计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 宿主自定的玩家键，原样回给伤害结果。
    pub key: u64,
    /// 水平位置 `[x, z]`（毫米）。
    pub pos_mm: [i64; 2],
}

/// 一次敌怪近战命中，伤害已按精英词缀与护甲结算，由宿主交给玩家体征。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobHit {
    /// 出手的敌怪编号。
    pub mob: u64,
    /// 被打的玩家键。
    pub player: u64,
    /// 实际应扣的生命。
    pub damage: u32,
}

/// 一次推进的结果，按敌怪顺序排列，宿主依次落实。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiOutput {
    /// 进入追击范围、应暂停被动游走的敌怪。
    pub frozen: Vec<u64>,
    /// 新位姿（移动或转向）。
    pub poses: Vec<(u64, ActorPose)>,
    /// 近战命中。
    pub hits: Vec<MobHit>,
}

impl CombatHost {
    /// 推进 `dt_ms` 的追击：每只在世敌怪找最近的玩家，进入索敌圈就追，进入触及圈且冷却过了就出手。
    /// 没有战斗记录的敌怪先按默认状态登记。出手时刻记入战斗状态。
    pub fn step_ai(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        mobs: &[(u64, ActorPose)],
        targets: &[Target],
        g: &dyn Ground,
    ) -> AiOutput {
        let mut out = AiOutput::default();
        for &(id, pose) in mobs {
            self.adopt_default(now_ms, id, &pose);
            let Some(mob) = self.view().enemies.get(&id) else {
                continue;
            };
            let (elite, last_attack_ms) = (mob.elite.clone(), mob.last_attack_ms);
            let near = targets.iter().map(|t| {
                let dx = t.pos_mm[0] - i64::from(pose.pos_mm[0]);
                let dz = t.pos_mm[1] - i64::from(pose.pos_mm[2]);
                (dx * dx + dz * dz, t.key, dx, dz)
            });
            let Some((dist_sq, key, dx, dz)) = near.min_by_key(|&(d, k, ..)| (d, k)) else {
                continue;
            };
            if dist_sq > MOB_AGGRO_RADIUS_MM * MOB_AGGRO_RADIUS_MM {
                continue;
            }
            out.frozen.push(id);
            let dist = (dist_sq as f64).sqrt().max(1.0);
            if dt_ms > 0 && dist > 1_200.0 {
                let speed_pct = elite.as_ref().map_or(100, Elite::speed_percent) as i64;
                let step = (MOB_CHASE_SPEED_MM_S * speed_pct / 100) * (dt_ms as i64) / 1_000;
                let move_x = (dx as f64 / dist * step as f64).round() as i32;
                let move_z = (dz as f64 / dist * step as f64).round() as i32;
                let yaw = ((dx as f64).atan2(dz as f64).to_degrees() * 1_000.0)
                    .round()
                    .rem_euclid(360_000.0) as i32;
                let nx = pose.pos_mm[0].saturating_add(move_x);
                let nz = pose.pos_mm[2].saturating_add(move_z);
                // 跟随地形：最多上一格、下两格；前方是墙或悬崖则原地转向不前进。
                let cur_y = pose.pos_mm[1].div_euclid(1_000);
                let next = match standable_feet(
                    g,
                    nx.div_euclid(1_000),
                    nz.div_euclid(1_000),
                    cur_y + 1,
                    3,
                ) {
                    Some(ground) => ActorPose {
                        pos_mm: [nx, ground[1] * 1_000, nz],
                        vel_mm_s: [0; 3],
                        yaw_mdeg: yaw,
                    },
                    None => ActorPose {
                        yaw_mdeg: yaw,
                        ..pose
                    },
                };
                out.poses.push((id, next));
            }
            if dist_sq <= MOB_ATTACK_RADIUS_MM * MOB_ATTACK_RADIUS_MM
                && now_ms >= last_attack_ms.saturating_add(MOB_ATTACK_COOLDOWN_MS)
            {
                let dmg_pct = elite.as_ref().map_or(100, Elite::damage_percent);
                let raw = (BASE_MOB_DAMAGE * dmg_pct / 100).max(1);
                let resolved = resolve(None, &NoArmor, raw, (1, 0), (0, 0), now_ms);
                out.hits.push(MobHit {
                    mob: id,
                    player: key,
                    damage: resolved.taken,
                });
                self.send(now_ms, &format!("attacked {id} {now_ms}"));
            }
        }
        out
    }
}
