//! 临时敌怪远离消失判定与 64 格刷怪名额统计（仅依赖游戏时间，不入存档）。
use mw_runtime::Coord;

use super::data::{
    HOUND_KIND, MOB_CAP_RADIUS_MM, MOB_DESPAWN_CHANCE_DENOM, MOB_DESPAWN_CHECK_MS,
    MOB_DESPAWN_DELAY_MS, MOB_DESPAWN_FAR_MM, MOB_DESPAWN_IDLE_MM,
};
use super::driver::CombatHost;
use mw_combat::judge;
use mw_runtime::{ActorPose, Residency};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// 远离消失掷骰的域分离标签，避免与刷怪和精英骰位碰撞。
pub const DESPAWN_ROLL_TAG: u64 = 0x4445_5350_4157_4e31;

/// 参与远离消失判定的一只活跃敌怪快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobCandidate {
    /// 实体编号。
    pub id: u64,
    /// 当前位姿（毫米）。
    pub pose: ActorPose,
    /// 实体留存策略；只有 [`Residency::Ephemeral`] 参与远离消失。
    pub residency: Residency,
}

/// 单只临时敌怪的远离消失计时状态（瞬态，读档或开档清零）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DespawnTrack {
    elapsed_ms: u64,
    last_ms: u64,
}

/// 宿主持有的瞬态远离消失计时表；`fork()` 时完整复制，不写入 `combat_state`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct DespawnState {
    tracks: BTreeMap<u64, DespawnTrack>,
}

impl DespawnState {
    pub(super) fn reset(&mut self, id: u64) {
        self.tracks.remove(&id);
    }

    pub(super) fn prune_gone(&mut self, live: &BTreeSet<u64>) {
        self.tracks.retain(|id, _| live.contains(id));
    }

    #[cfg(test)]
    pub(super) fn elapsed_ms(&self, id: u64) -> Option<u64> {
        self.tracks.get(&id).map(|t| t.elapsed_ms)
    }
}

/// 计算两点之间的三维距离平方（毫米平方，使用 `i128` 防止大坐标溢出）。
pub fn dist_sq_mm(a: [i64; 3], b: [i64; 3]) -> i128 {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dy = i128::from(a[1]) - i128::from(b[1]);
    let dz = i128::from(a[2]) - i128::from(b[2]);
    dx * dx + dy * dy + dz * dz
}

/// 返回 `pos_mm` 到 `players_mm` 中最近玩家的三维距离平方（毫米平方）；无玩家时返回 `None`。
pub fn nearest_player_dist_sq(pos_mm: [Coord; 3], players_mm: &[[i64; 3]]) -> Option<i128> {
    let mob = pos_mm.map(i64::from);
    players_mm.iter().map(|&p| dist_sq_mm(mob, p)).min()
}

/// 统计距 `center_mm` 三维距离不超过 [`MOB_CAP_RADIUS_MM`]（含边界）的活跃敌怪数量。
pub fn count_mobs_within_cap(mobs: &[(u64, ActorPose)], center_mm: [i64; 3]) -> usize {
    let limit_sq = i128::from(MOB_CAP_RADIUS_MM) * i128::from(MOB_CAP_RADIUS_MM);
    mobs.iter()
        .filter(|(_, pose)| dist_sq_mm(pose.pos_mm.map(i64::from), center_mm) <= limit_sq)
        .count()
}

/// 计算 `[prev_elapsed, next_elapsed]` 新跨过的掷骰秒序号区间。
///
/// 达到 [`MOB_DESPAWN_DELAY_MS`] 后每满 [`MOB_DESPAWN_CHECK_MS`] 触发一次；
/// 累计时间 `<= MOB_DESPAWN_DELAY_MS` 时绝不触发。
fn check_window(prev_elapsed: u64, next_elapsed: u64) -> Option<Range<u64>> {
    if next_elapsed < MOB_DESPAWN_DELAY_MS.saturating_add(MOB_DESPAWN_CHECK_MS) {
        return None;
    }
    let next_count = (next_elapsed - MOB_DESPAWN_DELAY_MS) / MOB_DESPAWN_CHECK_MS;
    let prev_count = if prev_elapsed < MOB_DESPAWN_DELAY_MS {
        0
    } else {
        (prev_elapsed - MOB_DESPAWN_DELAY_MS) / MOB_DESPAWN_CHECK_MS
    };
    (next_count > prev_count).then_some(prev_count..next_count)
}

/// 判断给定种子、实体编号与秒序号在本次远离消失掷骰中是否命中。
pub fn should_despawn_roll(seed: u64, id: u64, sec_seq: u64) -> bool {
    judge(seed, &[id, DESPAWN_ROLL_TAG, sec_seq]) % MOB_DESPAWN_CHANCE_DENOM == 0
}

impl CombatHost {
    /// 清零指定敌怪的远离消失计时（受击、锁定目标或玩家靠近时调用）。
    pub(super) fn reset_despawn_timer(&mut self, id: u64) {
        self.despawn.reset(id);
    }

    /// 检查给定活跃敌怪是否满足远离消失条件，返回应无掉落移除的实体编号列表（升序）。
    ///
    /// - 无玩家（`players_mm` 为空）时不移除任何敌怪。
    /// - 精英、工作犬与任何非 [`Residency::Ephemeral`] 个体一律豁免并清零计时。
    /// - 距最近玩家 `<= 32` 格时清零计时；`> 128` 格时立即列入移除列表。
    /// - 处于 `(32, 128]` 格时按游戏时间累计，满 30 秒后每满 1 秒按 1/40 确定性掷骰。
    pub fn step_despawn(
        &mut self,
        now_ms: u64,
        mobs: &[MobCandidate],
        players_mm: &[[i64; 3]],
    ) -> Vec<u64> {
        if players_mm.is_empty() {
            return Vec::new();
        }
        let idle_sq = i128::from(MOB_DESPAWN_IDLE_MM) * i128::from(MOB_DESPAWN_IDLE_MM);
        let far_sq = i128::from(MOB_DESPAWN_FAR_MM) * i128::from(MOB_DESPAWN_FAR_MM);
        let seed = self.seed();
        let mut removed = Vec::new();
        for cand in mobs {
            let exempt = cand.residency != Residency::Ephemeral
                || self.view().later.hounds.contains_key(&cand.id)
                || self
                    .view()
                    .enemies
                    .get(&cand.id)
                    .is_some_and(|e| e.elite.is_some() || e.kind == HOUND_KIND);
            if exempt {
                self.despawn.reset(cand.id);
                continue;
            }
            let Some(dist_sq) = nearest_player_dist_sq(cand.pose.pos_mm, players_mm) else {
                continue;
            };
            if dist_sq <= idle_sq {
                self.despawn.reset(cand.id);
                continue;
            }
            if dist_sq > far_sq {
                self.despawn.reset(cand.id);
                removed.push(cand.id);
                continue;
            }
            let track = self.despawn.tracks.entry(cand.id).or_insert(DespawnTrack {
                elapsed_ms: 0,
                last_ms: now_ms,
            });
            if now_ms < track.last_ms {
                continue;
            }
            let prev = track.elapsed_ms;
            let next = prev.saturating_add(now_ms - track.last_ms);
            track.last_ms = now_ms;
            track.elapsed_ms = next;
            if let Some(secs) = check_window(prev, next) {
                if secs
                    .into_iter()
                    .any(|sec| should_despawn_roll(seed, cand.id, sec))
                {
                    self.despawn.reset(cand.id);
                    removed.push(cand.id);
                }
            }
        }
        removed.sort_unstable();
        removed
    }

    #[cfg(test)]
    pub(super) fn despawn_elapsed_ms(&self, id: u64) -> Option<u64> {
        self.despawn.elapsed_ms(id)
    }
}
