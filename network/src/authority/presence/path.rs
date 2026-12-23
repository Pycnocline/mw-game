//! 逐步核对玩家走过的路。
//!
//! 客户端每帧重发全部没确认的步子，这里按编号跳过已采纳的，其余一步一步查限速和碰撞。
//! 某一步不能走时停在它前面，校正号加一：带旧校正号的路都是从错的地方走出来的，一律不看，
//! 直到客户端退回来重新走，免得同一个错误把人连拉几次。
use super::motion::{clear_with_height, Budget, CROUCH_HEIGHT, STAND_HEIGHT};
use super::stats::RejectReason;
use super::{aboard, chunk, lift, physics, Entry, PlayerPath, PlayerPose, Presence};
use crate::authority::state::AuthorityState;
use crate::dimension::DimScope;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::{MotionMode, MotionState, MoveMeta, PathStep};

/// 客户端有挖放还没结果时，走不过去的一步最多等多久才判为走错，毫秒。
const SETTLE_MS: u64 = 3000;

/// 核对通过的一步。
pub(super) struct Accepted {
    pub(super) pose: PlayerPose,
    pub(super) budget: Budget,
    pub(super) rel_vel: [f32; 3],
    pub(super) mode: MotionMode,
}

/// 一名玩家的路核对到哪了。
#[derive(Default)]
pub(super) struct Walk {
    /// 收到第一段路时跟客户端对上，之后由服务端递增。
    turn: Option<u32>,
    /// 最后采纳的步子。
    settled: u64,
    /// 从什么时候起在等客户端的挖放落定。
    waiting: Option<u64>,
}

impl Walk {
    pub(super) fn turn(&self) -> u32 {
        self.turn.unwrap_or_default()
    }

    /// 位置被改到别处：在途的路全部作废。
    pub(super) fn turn_away(&mut self) {
        self.turn = self.turn.map(|t| t.wrapping_add(1));
        self.waiting = None;
    }
}

impl AuthorityState {
    #[cfg(test)]
    pub(super) fn follow_path(
        &mut self,
        ticket: &[u8; 32],
        scope: &DimScope,
        path: &PlayerPath,
    ) -> Result<Presence> {
        self.follow_path_ext(ticket, scope, path, None)
            .map(|(reply, _)| reply)
    }

    /// 逐步核对一段路，可选携带并回执版本化 [`MoveMeta`]。
    pub(super) fn follow_path_ext(
        &mut self,
        ticket: &[u8; 32],
        scope: &DimScope,
        path: &PlayerPath,
        meta: Option<&MoveMeta>,
    ) -> Result<(Presence, Option<MoveMeta>)> {
        self.expire_players();
        let (id, generation) = self
            .grants
            .authorize_any(ticket)
            .context("presence access denied")?;
        self.dims
            .admit(id, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let digest = super::hash_ticket(ticket);
        let now = self.started.elapsed().as_millis() as u64;
        let ms = self.world.now_ms();
        let claimed = if let Some(m) = meta {
            let p = self.presence.0.get(&id).context("expired presence")?;
            let sp = path
                .steps
                .last()
                .and_then(|s| s.pose.aboard.map(|a| a.space));
            physics::verify_path_meta(self.cur_dim.as_str(), sp, ms, p.last_time_ms, p.version, m)
                .map_err(|e| {
                self.presence.2.record(RejectReason::Other);
                anyhow::anyhow!("{e}")
            })?
        } else {
            None
        };
        let p = self.presence.0.get_mut(&id).context("expired presence")?;
        ensure!(
            p.lease == path.lease && p.generation == generation && p.digest == digest,
            "stale lease"
        );
        p.last_ms = now;
        let turn = *p.walk.turn.get_or_insert(path.turn);
        if turn == path.turn && self.walk_steps(id, ticket, path, now, claimed) {
            self.settle_in(id, now);
        }
        let players = self.visible(id, ticket);
        let p = &self.presence.0[&id];
        let pose = self.pose_now(id, p);
        let out_meta = meta.map(|_| {
            let sp = pose.aboard.map(|a| a.space);
            physics::server_meta(self.cur_dim.as_str(), sp, ms, p.version, p.mode, p.rel_vel)
        });
        Ok((
            Presence {
                lease: path.lease,
                sequence: p.walk.settled,
                turn: p.walk.turn(),
                pose,
                held: self.held_news(id, &players),
                players,
            },
            out_meta,
        ))
    }

    /// 走到不能走为止，返回有没有采纳至少一步。没有新步子也算站在原处。
    fn walk_steps(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        path: &PlayerPath,
        now: u64,
        claimed: Option<&MotionState>,
    ) -> bool {
        let creative = self.creative(id);
        let ms = self.world.now_ms();
        let settled = self.presence.0[&id].walk.settled;
        let mut moved = self.presence.0[&id].published;
        for step in path.steps.iter().filter(|s| s.sequence > settled) {
            // 步子按走到它的时刻算限速。整段路花的时间不会超过服务端自己等的时间。
            // 也不早于上一步，免得同一段时间算两遍。
            let spent = self.presence.0[&id].budget.spent_until();
            let at = ms.saturating_sub(step.age_ms.into()).max(spent);
            let accepted = self.try_step(id, ticket, step, (at, creative), claimed);
            if !self.presence.0.contains_key(&id) {
                return false;
            }
            let Some(accepted) = (match accepted {
                Ok(ok) => Some(ok),
                Err(reason) => {
                    let Some(p) = self.presence.0.get_mut(&id) else {
                        return false;
                    };
                    let since = *p.walk.waiting.get_or_insert(now);
                    if !path.unsettled || now.saturating_sub(since) >= SETTLE_MS {
                        self.presence.2.record(reason);
                        p.walk.turn_away();
                    }
                    None
                }
            }) else {
                break;
            };
            let Some(p) = self.presence.0.get_mut(&id) else {
                return false;
            };
            p.walk.settled = step.sequence;
            p.walk.waiting = None;
            self.adopt(id, accepted, at);
            moved = true;
        }
        moved
    }

    /// 走不通时补载缺的区块再试一次：客户端已经有的区块，服务端可能刚卸掉。
    fn try_step(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        step: &PathStep,
        when: (u64, bool),
        claimed: Option<&MotionState>,
    ) -> std::result::Result<Accepted, RejectReason> {
        // 步子很密，几步微小的位移就能冒充滑行越滑越快，所以惯性不从上一步累积，只认参考系给的。
        let judge = |st: &Self| {
            let from = (&st.presence.0[&id], MotionMode::Active);
            st.judge(id, ticket, from, step.pose, when, claimed)
        };
        let p = &self.presence.0[&id];
        let first = judge(self);
        if !matches!(first, Err(RejectReason::Collision)) {
            return first;
        }
        let ends = [p.pose.feet, step.pose.feet];
        let mut loaded = false;
        for [x, y, z] in ends {
            for (dx, dy, dz) in [-0.3, 0.3].into_iter().flat_map(|dx| {
                [0., 1.8]
                    .into_iter()
                    .flat_map(move |dy| [-0.3, 0.3].map(|dz| (dx, dy, dz)))
            }) {
                let at = chunk([x + dx, y + dy, z + dz]);
                if !self.is_resident(at) && self.grants.authorize(ticket, at).is_some() {
                    loaded |= self.ensure_resident(at).is_ok();
                }
            }
        }
        if loaded {
            judge(self)
        } else {
            first
        }
    }

    /// 从已采纳的位置走到 `proposed` 行不行。`mode` 是上一步的运动模式，`(ms, creative)` 是走到的
    /// 时刻和是不是创造身份，`claimed` 是客户端自报的运动状态。
    pub(super) fn judge(
        &self,
        id: PlayerId,
        ticket: &[u8; 32],
        (p, mode): (&Entry, MotionMode),
        proposed: PlayerPose,
        (ms, creative): (u64, bool),
        claimed: Option<&MotionState>,
    ) -> std::result::Result<Accepted, RejectReason> {
        if !mw_world::pos_in_horizontal_f32(proposed.feet) {
            return Err(RejectReason::Other);
        }
        if p.pose.aboard.is_some() || proposed.aboard.is_some() {
            let from = (&p.pose, &p.budget, p.rel_vel, mode, p.last_time_ms);
            let (pose, budget, rel_vel, mode) =
                aboard::step(self, ticket, from, proposed, (ms, creative), claimed)
                    .ok_or(RejectReason::Collision)?;
            return Ok(Accepted {
                pose,
                budget,
                rel_vel,
                mode,
            });
        }
        let (from, to) = (p.pose.feet, proposed.feet);
        let height = if proposed.crouching {
            CROUCH_HEIGHT
        } else {
            STAND_HEIGHT
        };
        let dt = ms.saturating_sub(p.last_time_ms) as f32 * 0.001;
        let way = std::array::from_fn(|i| to[i] - from[i]);
        let sample = physics::sample_frame(self, None, ms);
        let passive = physics::passive_drift(&sample, from, p.rel_vel, mode, dt);
        let allowance = self.allowance(id);
        let horiz_cap = if !creative && self.diets.sprint_blocked(id.0) {
            5.8
        } else {
            22.
        } * allowance.limit_scale();
        // 开了 `/fly` 的按创造身份的飞行上限算。
        let creative = creative || allowance.fly;
        let try_lift = || {
            // 升降台穿层：不沿途查碰撞，只核对两端与落点。
            let hop = lift::lift_hop(self, from, to, proposed.lift)
                && clear_with_height(self, ticket, to, to, STAND_HEIGHT);
            hop.then(|| Accepted {
                pose: proposed,
                budget: p.budget.restart(ms),
                rel_vel: [0.0; 3],
                mode: MotionMode::Active,
            })
        };
        if physics::verify_declared_motion(claimed, false, false, creative).is_err() {
            return try_lift().ok_or(RejectReason::Speed);
        }
        let Some(budget) =
            physics::consume_with_passive_capped(&p.budget, ms, way, passive, creative, horiz_cap)
        else {
            return try_lift().ok_or(RejectReason::Speed);
        };
        if !clear_with_height(self, ticket, from, to, height)
            || !aboard::beside(self, ticket, from, to, ms, proposed.crouching)
        {
            return try_lift().ok_or(RejectReason::Collision);
        }
        let (mode, rel_vel) = physics::infer_motion(false, false, way, passive, dt);
        Ok(Accepted {
            pose: proposed,
            budget,
            rel_vel,
            mode,
        })
    }
}
