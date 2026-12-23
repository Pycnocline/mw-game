//! 挨打与出手的画面反馈：全身乘色变红、被打死时倒下、出手时前扑。
//! 只管画面表现，按客户端单调时钟走，绝不读取 `simulation.now_ms()`，单机联机同一套。

use crate::game::VoxelGame;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

pub(crate) mod death;
mod hurt;
pub use hurt::{
    hurt_intensity, ActorHurtEvent, HURT_FADE_MS, HURT_HOLD_MS, HURT_TINT, HURT_TOTAL_MS,
};

const HURT_DURATION: Duration = Duration::from_millis(HURT_TOTAL_MS);
/// 本地近战预测等待服务端序号确认的最长时间（毫秒），超时后自动作废，避免吞掉后续真实受击。
const PREDICT_TTL: Duration = Duration::from_millis(HURT_TOTAL_MS * 2);
const STRIKE: Duration = Duration::from_millis(350);
/// 出手时最多前倾多少，弧度。
const LUNGE: f32 = 0.45;
/// 联机时多近的敌怪算打到了自己，格。
const REACH: f32 = 3.0;
/// 未被消费时受击表现事件队列的上限。
const MAX_HURT_EVENTS: usize = 256;

#[derive(Clone, Copy, Debug)]
struct HurtFlash {
    started_at: Instant,
}

#[derive(Clone, Copy, Debug)]
struct PredictedHit {
    count: u16,
    last_at: Instant,
}

#[derive(Default)]
pub(crate) struct Motions {
    /// 当前仍在红闪期内的生物，过期即删。
    hurt: BTreeMap<u64, HurtFlash>,
    /// 等待服务端 `hurt_seq` 确认的本地近战预测次数，防止重复触发红闪与火花。
    predicted: BTreeMap<u64, PredictedHit>,
    /// 已确认死亡的生物残影，卸载或单纯挨打不入表。
    pub(crate) dying: death::DyingMap,
    strikes: BTreeMap<u64, Instant>,
    /// 待消费的受击表现事件队列。
    hurt_events: VecDeque<ActorHurtEvent>,
    /// 本进程累计触发的受击事件数，用于单机派发去重。
    pub(crate) event_count: u64,
}

impl Motions {
    /// 生物 `id` 出手打了人。
    pub(crate) fn strike(&mut self, id: u64) {
        let now = Instant::now();
        self.strikes
            .retain(|_, at| now.saturating_duration_since(*at) < STRIKE);
        self.strikes.insert(id, now);
    }

    /// 生物 `id` 受到伤害：在单调时钟 `now` 启动红闪并推入受击事件。
    pub(crate) fn record_hurt(
        &mut self,
        id: u64,
        pos: Option<[f32; 3]>,
        predicted: bool,
        now: Instant,
    ) {
        self.prune_at(now);
        self.hurt.insert(id, HurtFlash { started_at: now });
        if predicted {
            let entry = self.predicted.entry(id).or_insert(PredictedHit {
                count: 0,
                last_at: now,
            });
            entry.count = entry.count.saturating_add(1);
            entry.last_at = now;
        }
        if self.hurt_events.len() == MAX_HURT_EVENTS {
            self.hurt_events.pop_front();
        }
        self.hurt_events.push_back(ActorHurtEvent {
            actor_id: id,
            pos,
            predicted,
        });
        self.event_count = self.event_count.wrapping_add(1);
    }

    /// 单机玩法包结算伤害的便捷入口。
    pub(crate) fn hurt(&mut self, id: u64, pos: Option<[f32; 3]>) {
        self.record_hurt(id, pos, false, Instant::now());
    }

    /// 处理服务端下发的 `hurt_seq` 增量：先抵扣本地预测次数，仍有剩余才触发红闪与事件。
    pub(crate) fn on_remote_hurt_delta(
        &mut self,
        id: u64,
        delta: u16,
        pos: Option<[f32; 3]>,
        now: Instant,
    ) {
        if delta == 0 {
            return;
        }
        self.prune_at(now);
        let mut remaining = delta;
        if let Some(pred) = self.predicted.get_mut(&id) {
            let eat = pred.count.min(remaining);
            pred.count -= eat;
            remaining -= eat;
            if pred.count == 0 {
                self.predicted.remove(&id);
            }
        }
        if remaining > 0 {
            self.record_hurt(id, pos, false, now);
        }
    }

    /// 丢弃已经不在可见集合里的远端预测记录。
    pub(crate) fn retain_predicted(&mut self, keep: impl Fn(&u64) -> bool) {
        self.predicted.retain(|id, _| keep(id));
    }

    /// 比较前后两份远端 `hurt_seq` 表，清理离场预测并触发新增伤害的红闪与事件。
    pub(crate) fn sync_remote_hurt(
        &mut self,
        prev: &BTreeMap<u64, u16>,
        next: &BTreeMap<u64, u16>,
        pos_of: impl Fn(u64) -> Option<[f32; 3]>,
    ) {
        let now = Instant::now();
        self.retain_predicted(|id| next.contains_key(id));
        for (&id, &seq) in next {
            let Some(&old) = prev.get(&id) else {
                continue;
            };
            let delta = seq.wrapping_sub(old);
            if delta > 0 {
                self.on_remote_hurt_delta(id, delta, pos_of(id), now);
            }
        }
        self.prune_at(now);
    }

    /// 标记生物 `id` 已死亡并启动 1.0 s 倒地下沉缩小残影。
    pub(crate) fn mark_dying(&mut self, id: u64, seen: ActorRenderInstance, now: Instant) {
        self.predicted.remove(&id);
        self.strikes.remove(&id);
        self.dying.start(id, seen, now);
    }

    /// 生物被卸载或离开视距时立即清除全部表现状态，不播放死亡动画。
    pub(crate) fn forget_actor(&mut self, id: u64) {
        self.hurt.remove(&id);
        self.predicted.remove(&id);
        self.dying.forget(id);
        self.strikes.remove(&id);
    }

    /// 清理所有已过期的红闪、预测、倒下和前扑条目；返回刚结束死亡动画的烟团坐标。
    pub(crate) fn prune_at(&mut self, now: Instant) -> Vec<[f32; 3]> {
        self.hurt
            .retain(|_, h| now.saturating_duration_since(h.started_at) < HURT_DURATION);
        self.predicted
            .retain(|_, p| now.saturating_duration_since(p.last_at) < PREDICT_TTL);
        self.strikes
            .retain(|_, at| now.saturating_duration_since(*at) < STRIKE);
        self.dying.prune_finished(now)
    }

    /// 读取生物 `id` 在 `now` 时刻的受击变红强度；死亡前 0.4 s 保持满强度。
    pub(crate) fn hurt_at(&self, id: u64, now: Instant) -> f32 {
        let hit = self.hurt.get(&id).map_or(0.0, |h| {
            hurt_intensity(now.saturating_duration_since(h.started_at).as_millis() as u64)
        });
        hit.max(self.dying.hurt_intensity(id, now))
    }

    #[cfg(test)]
    pub(crate) fn hurt_entry_count(&self) -> usize {
        self.hurt.len()
    }
}

impl VoxelGame {
    /// 联机只知道自己掉了血：让身边最近的敌怪做出手的动作。
    pub(crate) fn nearest_mob_strikes(&mut self) {
        let me = self.player.body.pos.as_vec3().to_array();
        let gap = |a: &ActorRenderInstance| (a.pos[0] - me[0]).hypot(a.pos[2] - me[2]);
        let nearest = self
            .actor_instances(1.0)
            .into_iter()
            .filter(|a| a.kind_name.starts_with("base:mob_") && gap(a) < REACH)
            .min_by(|a, b| gap(a).total_cmp(&gap(b)));
        if let Some(mob) = nearest {
            self.dim.actors.motions.strike(mob.id);
        }
    }

    /// 生物 `id` 此刻画在哪；要在可能移除它的动作之前取。
    pub(crate) fn seen_actor(&self, id: u64) -> Option<ActorRenderInstance> {
        self.actor_instances(1.0).into_iter().find(|a| a.id == id)
    }

    /// 记录受击表现（不创建死亡残影；死亡残影须经 `mark_dying` 明确标记）。
    pub(crate) fn hit_feedback_with_flag(
        &mut self,
        id: u64,
        seen: Option<ActorRenderInstance>,
        trigger_hurt: bool,
    ) {
        let now = Instant::now();
        let pos = seen.as_ref().map(|a| a.pos);
        if trigger_hurt {
            self.dim.actors.motions.record_hurt(id, pos, false, now);
        }
    }

    /// 生物 `id` 挨了打（仅红闪与火花）。
    pub(crate) fn hit_feedback(&mut self, id: u64, seen: Option<ActorRenderInstance>) {
        self.hit_feedback_with_flag(id, seen, true);
    }

    /// 联机本地近战命中预测：立刻变红并记录待抵扣次数（不创建死亡残影）。
    pub(crate) fn predict_hurt_actor(&mut self, id: u64) {
        let now = Instant::now();
        let pos = self.seen_actor(id).map(|a| a.pos);
        self.dim.actors.motions.record_hurt(id, pos, true, now);
    }

    /// 每帧清理已过期的受击与动作条目，并为播完死亡动画的生物发射烟团事件。
    pub(crate) fn prune_motions(&mut self) {
        let smoke = self.dim.actors.motions.prune_at(Instant::now());
        for at in smoke {
            self.emit_actor_death_fx(at);
        }
    }

    /// 当前生物 `id` 的受击变红强度（`0.0..=1.0`），过期返回 `0.0`。
    pub fn actor_hurt(&self, id: u64) -> f32 {
        self.dim.actors.motions.hurt_at(id, Instant::now())
    }

    /// 取走自上次以来产生的全部生物受击表现事件（供命中火花等消费）。
    pub fn drain_hurt_events(&mut self) -> Vec<ActorHurtEvent> {
        self.dim.actors.motions.hurt_events.drain(..).collect()
    }

    #[cfg(test)]
    pub(crate) fn actor_is_flashing(&self, id: u64) -> bool {
        self.actor_hurt(id) > 0.0
    }

    /// 出手前扑的幅度。
    pub(crate) fn strike_tip(&self, id: u64) -> Tip {
        let t = self
            .dim
            .actors
            .motions
            .strikes
            .get(&id)
            .map(Instant::elapsed);
        let lean = t.filter(|t| *t < STRIKE).map_or(0.0, |t| {
            (t.as_secs_f32() / STRIKE.as_secs_f32() * PI).sin() * LUNGE
        });
        Tip {
            lean,
            ..Tip::default()
        }
    }

    /// 刚被打死、还在播放倒地下沉缩小动画的生物。
    pub(crate) fn falling_actors(&self) -> Vec<(ActorRenderInstance, Tip)> {
        self.dim
            .actors
            .motions
            .dying
            .falling_at(Instant::now(), |id| self.actor_record(id).is_some())
    }
}

#[cfg(test)]
mod tests;
