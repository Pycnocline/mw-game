//! 敌怪追击与近战：只算决定，不碰世界。宿主把位姿与玩家伤害落实到自己的世界。

use super::data::{
    ARCHER_COOLDOWN_MS, ARCHER_HOLD_MAX_MM, ARCHER_HOLD_MIN_MM, ARCHER_RANGE_MM, BASE_MOB_DAMAGE,
    MOB_AGGRO_RADIUS_MM, MOB_ARCHER_KIND, MOB_ATTACK_COOLDOWN_MS, MOB_ATTACK_RADIUS_MM,
    MOB_BLINKER_KIND, MOB_CHASE_SPEED_MM_S, MOB_SHOCKER_KIND, MOB_SPEC,
};
use super::driver::CombatHost;
use super::ground::{line_clear, standable_feet, Ground};
use mw_behavior::{steer, Heading, Stride};
use mw_combat::{resolve, Elite, NoArmor};
use mw_runtime::ActorPose;

/// 远程敌怪的眼高（毫米），视线从这里出发。
const ARCHER_EYE_MM: i64 = 1_500;
/// 近战够得着的高低差，毫米：上下差一格半以内。
const MELEE_RISE_MM: i64 = 1_800;

/// 一名可被追击的玩家，水平位置以毫米计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 宿主自定的玩家键，原样回给伤害结果。
    pub key: u64,
    /// 水平位置 `[x, z]`（毫米）。
    pub pos_mm: [i64; 2],
    /// 玩家眼睛的高度（毫米），远程敌怪用它判断视线。
    pub eye_y_mm: i64,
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
    /// 这一步没有目标、在闲逛或张望的敌怪；宿主同样要暂停它们的被动游走。
    pub idle: Vec<u64>,
    /// 闲逛走出的新位姿。宿主先落实它们再落实 `poses`，震开等结果以后者为准。
    pub strolls: Vec<(u64, ActorPose)>,
    /// 近战命中。
    pub hits: Vec<MobHit>,
    /// 被敌怪打垮的路障或护墙所在方块，宿主把它们从世界里拿掉。
    pub broken: Vec<[i32; 3]>,
    /// 自爆的震荡者；被震开生物的新位姿已并入 `poses`，宿主还要把这些震荡者从世界里拿掉。
    pub bursts: Vec<super::Burst>,
}

impl CombatHost {
    /// 推进 `dt_ms`：没有目标的敌怪闲逛；每只在世敌怪找最近的玩家，进入索敌圈就追，进入触及圈且冷却过了就出手。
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
        // 新手保护期内的玩家不是目标，敌怪不会盯上他。
        let targets: Vec<Target> = targets
            .iter()
            .copied()
            .filter(|t| self.admit(now_ms, t.key))
            .collect();
        let sites = self.view().later.sites.clone();
        for &(id, pose) in mobs {
            // 先前某只震荡者自爆把它震开了：从新位置起算。
            let pose = out
                .poses
                .iter()
                .rev()
                .find(|(i, _)| *i == id)
                .map_or(pose, |&(_, p)| p);
            self.adopt_default(now_ms, id, &pose);
            let cell = pose.pos_mm.map(|v| v.div_euclid(1_000));
            if self.view().enemies.get(&id).is_some_and(|m| m.pos != cell) {
                let [x, y, z] = cell;
                self.send(now_ms, &format!("move {id} {x} {y} {z}"));
            }
            let Some(mob) = self.view().enemies.get(&id) else {
                continue;
            };
            // 瞬移幼体是中立的：不追玩家、不伤人，只推开震荡者、受袭后瞬移。
            if mob.kind == MOB_BLINKER_KIND {
                let live = live_poses(mobs, &out);
                let moved = out.poses.len();
                self.blinker_turn(now_ms, id, &pose, &live, g, &mut out);
                if out.poses.len() == moved {
                    let still = sites.rooted(id, now_ms);
                    self.stroll(
                        now_ms,
                        if still { 0 } else { dt_ms },
                        id,
                        &pose,
                        g,
                        &mut out,
                    );
                }
                continue;
            }
            let (elite, last_attack_ms) = (mob.elite.clone(), mob.last_attack_ms);
            let archer = mob.kind == MOB_ARCHER_KIND;
            let mob_is_shocker = mob.kind == MOB_SHOCKER_KIND;
            let (reach_mm, cooldown_ms) = if archer {
                (ARCHER_RANGE_MM, ARCHER_COOLDOWN_MS)
            } else {
                (MOB_ATTACK_RADIUS_MM, MOB_ATTACK_COOLDOWN_MS)
            };
            let near = targets.iter().map(|t| {
                let dx = t.pos_mm[0] - i64::from(pose.pos_mm[0]);
                let dz = t.pos_mm[1] - i64::from(pose.pos_mm[2]);
                (dx * dx + dz * dz, t.key, dx, dz, t.eye_y_mm)
            });
            // 高低也要算：隔着几层地面的怪既不追，也打不着。
            let rise_of = |eye_y: i64| (eye_y - i64::from(pose.pos_mm[1]) - ARCHER_EYE_MM).abs();
            let chased = near.min_by_key(|&(d, k, ..)| (d, k)).filter(|t| {
                t.0 <= MOB_AGGRO_RADIUS_MM * MOB_AGGRO_RADIUS_MM
                    && rise_of(t.4) <= MOB_AGGRO_RADIUS_MM
            });
            let Some((dist_sq, key, dx, dz, eye_y)) = chased else {
                let still = sites.rooted(id, now_ms);
                self.stroll(
                    now_ms,
                    if still { 0 } else { dt_ms },
                    id,
                    &pose,
                    g,
                    &mut out,
                );
                continue;
            };
            let rise = rise_of(eye_y);
            // 震荡者贴到触及圈就自爆：不伤玩家，把附近的生物震开，自己消失。
            if mob_is_shocker
                && dist_sq <= MOB_ATTACK_RADIUS_MM * MOB_ATTACK_RADIUS_MM
                && rise <= MELEE_RISE_MM
            {
                let live = live_poses(mobs, &out);
                let burst = self.shock_burst(now_ms, id, &pose, &live, g);
                out.poses.extend(burst.moved.iter().copied());
                out.bursts.push(burst);
                continue;
            }
            out.frozen.push(id);
            let dist = (dist_sq as f64).sqrt().max(1.0);
            // 前进为 1、后退为 -1、原地为 0：近战一路贴上去，远程保持在射程内的舒适距离。
            // 远程敌怪的视线：眼睛到眼睛之间有固体就看不见玩家，不射击，只会设法靠近。
            // 近战也要看得见才打得到，不能隔墙伤人；追人时不管看不看得见。
            let sees = line_clear(
                g,
                [
                    i64::from(pose.pos_mm[0]),
                    i64::from(pose.pos_mm[1]) + ARCHER_EYE_MM,
                    i64::from(pose.pos_mm[2]),
                ],
                [t_x(&pose, dx), eye_y, t_z(&pose, dz)],
            );
            let heading: i64 = if !archer {
                i64::from(dist > 1_200.0)
            } else if !sees || dist > ARCHER_HOLD_MAX_MM as f64 {
                1
            } else if dist < ARCHER_HOLD_MIN_MM as f64 {
                -1
            } else {
                0
            };
            let rooted = sites.rooted(id, now_ms);
            if dt_ms > 0 && !rooted && (heading != 0 || archer) {
                let speed_pct = elite.as_ref().map_or(100, Elite::speed_percent) as i64
                    * i64::from(sites.speed_percent(id, now_ms))
                    / 100;
                let step =
                    heading * (MOB_CHASE_SPEED_MM_S * speed_pct / 100) * (dt_ms as i64) / 1_000;
                let move_x = (dx as f64 / dist * step as f64).round() as i32;
                let move_z = (dz as f64 / dist * step as f64).round() as i32;
                let yaw = ((dx as f64).atan2(dz as f64).to_degrees() * 1_000.0)
                    .round()
                    .rem_euclid(360_000.0) as i32;
                let nx = pose.pos_mm[0].saturating_add(move_x);
                let nz = pose.pos_mm[2].saturating_add(move_z);
                // 跟随地形：最多上一格、下两格；前方是墙或悬崖则原地转向不前进。
                let cur_y = pose.pos_mm[1].div_euclid(1_000);
                let (cx, cz) = (nx.div_euclid(1_000), nz.div_euclid(1_000));
                let blocker = [cur_y, cur_y + 1]
                    .into_iter()
                    .map(|y| [cx, y, cz])
                    .find(|&p| sites.has_durable(p));
                let next = if let Some(at) = blocker {
                    // 路障与护墙挡路：敌怪停下来打它，冷却与对玩家的近战共用。
                    if now_ms >= last_attack_ms.saturating_add(cooldown_ms) {
                        let pct = elite.as_ref().map_or(100, Elite::damage_percent);
                        let dmg = (BASE_MOB_DAMAGE * pct / 100).max(1);
                        let [bx, by, bz] = at;
                        let down = self.send_n(now_ms, &format!("site_hit {bx} {by} {bz} {dmg}"));
                        self.send(now_ms, &format!("attacked {id} {now_ms}"));
                        if down == Some(1) {
                            self.send(now_ms, &format!("site_remove {bx} {by} {bz}"));
                            out.broken.push(at);
                        }
                    }
                    ActorPose {
                        yaw_mdeg: yaw,
                        ..pose
                    }
                } else {
                    match standable_feet(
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
                        // 正前方是墙或深坑：绕过去。后退的弓手只停下。
                        None => detour(g, &pose, yaw, step).unwrap_or(ActorPose {
                            yaw_mdeg: yaw,
                            ..pose
                        }),
                    }
                };
                out.poses.push((id, next));
            }
            if sees
                && (archer || rise <= MELEE_RISE_MM)
                && dist_sq <= reach_mm * reach_mm
                && now_ms >= last_attack_ms.saturating_add(cooldown_ms)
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

/// 直走不通时绕行一步；`step` 不是向前走时返回 `None`。
fn detour(g: &dyn Ground, pose: &ActorPose, yaw: i32, step: i64) -> Option<ActorPose> {
    if step <= 0 {
        return None;
    }
    let stride = Stride {
        half_width_mm: MOB_SPEC.half_width_mm,
        length_mm: step,
        drop: 2,
    };
    let facing = Heading::from_yaw(pose.yaw_mdeg);
    let want = Heading::from_yaw(yaw);
    let (pos_mm, heading) = steer(&|p| g.cell(p), pose.pos_mm, facing, want, stride)?;
    Some(ActorPose {
        pos_mm,
        vel_mm_s: [0; 3],
        yaw_mdeg: heading.yaw_mdeg(),
    })
}

/// 此刻在世（未自爆）的敌怪，位姿取本轮已算出的最新值。
fn live_poses(mobs: &[(u64, ActorPose)], out: &AiOutput) -> Vec<(u64, ActorPose)> {
    mobs.iter()
        .filter(|(o, _)| !out.bursts.iter().any(|b| b.mob == *o))
        .map(|&(o, p)| {
            let latest = out.poses.iter().rev().find(|(i, _)| *i == o);
            (o, latest.map_or(p, |&(_, q)| q))
        })
        .collect()
}

fn t_x(pose: &ActorPose, dx: i64) -> i64 {
    i64::from(pose.pos_mm[0]) + dx
}

fn t_z(pose: &ActorPose, dz: i64) -> i64 {
    i64::from(pose.pos_mm[2]) + dz
}
