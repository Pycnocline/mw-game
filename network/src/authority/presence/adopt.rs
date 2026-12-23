//! 采纳已核对通过的一步移动，并按权威位移累计饮食活动消耗。
use super::path::Accepted;
use super::AuthorityState;
use mw_session::PlayerId;

impl AuthorityState {
    /// 身份取服务端的记录。
    pub(in crate::authority) fn creative(&self, id: PlayerId) -> bool {
        self.players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
    }

    /// 这名玩家被指令放宽了多少。
    pub(in crate::authority) fn allowance(&self, id: PlayerId) -> mw_cheats::Motion {
        self.presence.3.get(&id).copied().unwrap_or_default()
    }

    /// 采纳在 `ms` 走到的一步，并累计权威移动活动消耗。
    pub(super) fn adopt(&mut self, id: PlayerId, step: Accepted, ms: u64) {
        let mut pose = step.pose;
        // 方向只用于核对本次移动，不留在位姿里转发给别人。
        pose.lift = None;
        let creative = self.creative(id);
        let in_water = self.surroundings(id).in_water;
        let mut act = mw_mod_diet::Activity::default();
        let prev_chunk = self.presence.0.get(&id).map(|p| super::chunk(p.pose.feet));
        if let Some(p) = self.presence.0.get_mut(&id) {
            let dt_ms = ms.saturating_sub(p.last_time_ms);
            if !creative && p.pose.aboard.is_none() && pose.aboard.is_none() && dt_ms > 0 {
                let d = [
                    pose.feet[0] - p.pose.feet[0],
                    pose.feet[1] - p.pose.feet[1],
                    pose.feet[2] - p.pose.feet[2],
                ];
                let horiz = d[0].hypot(d[2]);
                if horiz.is_finite() && horiz <= 4.0 {
                    let speed = horiz / (dt_ms as f32 * 0.001);
                    let mm = (horiz * 1000.0).round() as u32;
                    let sprinting = speed > 4.9;
                    if in_water {
                        act.swim_mm = mm;
                    } else if sprinting {
                        act.sprint_mm = mm;
                    }
                    if d[1] > 0.12 && p.rel_vel[1] <= 0.1 {
                        if sprinting {
                            act.sprint_jumps = 1;
                        } else {
                            act.jumps = 1;
                        }
                    }
                }
            }
            (p.pose, p.budget, p.published) = (pose, step.budget, true);
            (p.rel_vel, p.mode, p.last_time_ms) = (step.rel_vel, step.mode, ms);
            p.version = p.version.saturating_add(1);
        }
        self.diets.record_activity(id.0, act);
        self.grants.track_position(id, pose.feet);
        if prev_chunk != Some(super::chunk(pose.feet)) {
            self.reconcile_residency();
        }
        // 每一步都带上：网络一卡就攒下好几步，只看最后一步会当成人一下跳远了，把载具丢下。
        self.drag_vehicle(id, pose.feet);
    }

    /// 一次上报核对完，按最后的位置更新其余状态。
    pub(super) fn settle_in(&mut self, id: PlayerId, now: u64) {
        let feet = self.presence.0[&id].pose.feet;
        self.active_players.insert(id, now);
        self.drag_vehicle(id, feet);
    }
}
