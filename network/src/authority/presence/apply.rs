//! 位姿更新主流程：入场恢复（复用持久化记录）、元数据核验、统一物理核对与回执构造。
use super::motion::{clear, Budget};
use super::{aboard, hash_ticket, lift, persist, physics, Entry};
use super::{AuthorityState, PlayerMove, PlayerPose, Presence};
use anyhow::{anyhow, ensure, Context, Result};
use mw_wire::{MotionMode, MoveMeta};

impl AuthorityState {
    #[cfg(test)]
    pub(super) fn update_presence(
        &mut self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
        input: PlayerMove,
    ) -> Result<Presence> {
        self.update_presence_ext(ticket, scope, input, None)
            .map(|(p, _)| p)
    }

    /// 核对一次带可选版本化 [`MoveMeta`] 的入场、移动或离开请求。
    pub(super) fn update_presence_ext(
        &mut self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
        input: PlayerMove,
        meta: Option<&MoveMeta>,
    ) -> Result<(Presence, Option<MoveMeta>)> {
        self.expire_players();
        let (id, generation) = self
            .grants
            .authorize_any(ticket)
            .context("presence access denied")?;
        // 入队之后才发生的换维也使这条位姿作废：在写任何状态之前再判一次。
        self.dims
            .admit(id, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let digest = hash_ticket(ticket);
        let now = self.started.elapsed().as_millis() as u64;
        let ms = self.world.now_ms();
        if input.lease == 0 {
            return self.admit_presence(ticket, (id, generation, digest), input, meta, (now, ms));
        }
        let p = self.presence.0.get(&id).context("expired presence")?;
        let (lease, sequence) = (input.lease, input.sequence);
        ensure!(
            p.lease == lease && p.generation == generation && p.digest == digest,
            "stale lease"
        );
        ensure!(
            sequence > p.last_input.sequence || input == p.last_input,
            "stale movement"
        );
        let Some(proposed) = input.pose else {
            let pose = self.pose_now(id, p);
            let out_meta = meta.map(|_| {
                let sp = pose.aboard.map(|a| a.space);
                physics::server_meta(self.cur_dim.as_str(), sp, ms, p.version, p.mode, p.rel_vel)
            });
            self.note_logout(id);
            self.leave(id);
            return Ok((
                Presence {
                    lease,
                    sequence,
                    pose,
                    players: Vec::new(),
                    held: None,
                },
                out_meta,
            ));
        };
        if input != p.last_input {
            self.apply_presence_move(ticket, id, input, proposed, meta, (now, ms))?;
        }
        let players = self.visible(id, ticket);
        let cur = &self.presence.0[&id];
        let pose = self.pose_now(id, cur);
        let out_meta = meta.map(|_| {
            let sp = pose.aboard.map(|a| a.space);
            physics::server_meta(
                self.cur_dim.as_str(),
                sp,
                ms,
                cur.version,
                cur.mode,
                cur.rel_vel,
            )
        });
        Ok((
            Presence {
                lease,
                sequence,
                pose,
                held: self.held_news(id, &players),
                players,
            },
            out_meta,
        ))
    }

    fn admit_presence(
        &mut self,
        ticket: &[u8; 32],
        (id, generation, digest): (mw_session::PlayerId, u64, [u8; 32]),
        input: PlayerMove,
        meta: Option<&MoveMeta>,
        (now, ms): (u64, u64),
    ) -> Result<(Presence, Option<MoveMeta>)> {
        ensure!(!self.presence.0.contains_key(&id), "player already joined");
        super::super::spawn::prepare_landing(self, ticket);
        let restored = self
            .decks
            .saved_players
            .get(&id)
            .and_then(|s| persist::resolve_restore(self, ticket, id, s, ms));
        let (pose, rel_vel, mode, version) = match restored {
            Some(ok) => ok,
            None => {
                let feet = super::super::spawn::landing_feet(self, ticket)?;
                ensure!(clear(self, ticket, feet, feet), "spawn unavailable");
                let pose = PlayerPose {
                    feet,
                    ..Default::default()
                };
                (pose, [0.0; 3], MotionMode::Passive, 0)
            }
        };
        let mut bytes = [0; 8];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|_| anyhow!("lease unavailable"))?;
        let lease = u64::from_le_bytes(bytes).max(1);
        self.presence.0.insert(
            id,
            Entry {
                digest,
                generation,
                lease,
                last_ms: now,
                last_input: input,
                pose,
                published: false,
                budget: Budget::new(ms),
                told: Default::default(),
                rel_vel,
                last_time_ms: ms,
                version,
                mode,
            },
        );
        self.presence.1.remove(&id);
        self.grants.track_position(id, pose.feet);
        let out_meta = meta.map(|_| {
            let sp = pose.aboard.map(|a| a.space);
            physics::server_meta(self.cur_dim.as_str(), sp, ms, version, mode, rel_vel)
        });
        Ok((
            Presence {
                lease,
                sequence: 0,
                pose,
                players: Vec::new(),
                held: None,
            },
            out_meta,
        ))
    }

    fn apply_presence_move(
        &mut self,
        ticket: &[u8; 32],
        id: mw_session::PlayerId,
        input: PlayerMove,
        proposed: PlayerPose,
        meta: Option<&MoveMeta>,
        (now, ms): (u64, u64),
    ) -> Result<()> {
        let p = &self.presence.0[&id];
        if let Some(m) = meta {
            let sp = proposed.aboard.map(|a| a.space);
            physics::verify_meta(self.cur_dim.as_str(), sp, ms, p.last_time_ms, p.version, m)
                .map_err(|e| anyhow!("{e}"))?;
        }
        let creative = self
            .players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
        let claimed = meta.map(|m| &m.motion);
        let accepted = if p.pose.aboard.is_none() && proposed.aboard.is_none() {
            let (from, to) = (p.pose.feet, proposed.feet);
            let dt = ms.saturating_sub(p.last_time_ms) as f32 * 0.001;
            let way = std::array::from_fn(|i| to[i] - from[i]);
            let sample = physics::sample_frame(self, None, ms);
            let passive = physics::passive_drift(&sample, from, p.rel_vel, p.mode, dt);
            physics::verify_declared_motion(claimed, false, false, creative)
                .ok()
                .and_then(|_| physics::consume_with_passive(&p.budget, ms, way, passive, creative))
                .filter(|_| clear(self, ticket, from, to))
                .filter(|_| aboard::beside(self, ticket, from, to, ms))
                .map(|budget| {
                    let (mode, vel) = physics::infer_motion(false, false, way, passive, dt);
                    (proposed, budget, vel, mode)
                })
                .or_else(|| {
                    // 升降台穿层：不沿途查碰撞，只核对两端与落点。
                    let hop = lift::lift_hop(self, from, to, proposed.lift)
                        && clear(self, ticket, to, to);
                    hop.then(|| (proposed, p.budget.restart(ms), [0.0; 3], MotionMode::Active))
                })
        } else {
            aboard::step(
                self,
                ticket,
                (&p.pose, &p.budget, p.rel_vel, p.mode, p.last_time_ms),
                proposed,
                (ms, creative),
                claimed,
            )
        };
        let p = self.presence.0.get_mut(&id).unwrap();
        p.last_input = input;
        p.last_ms = now;
        if let Some((mut pose, budget, rel_vel, mode)) = accepted {
            // 方向只用于核对本次移动，不留在位姿里转发给别人。
            pose.lift = None;
            p.budget = budget;
            p.pose = pose;
            p.published = true;
            p.rel_vel = rel_vel;
            p.last_time_ms = ms;
            p.version = p.version.saturating_add(1);
            p.mode = mode;
            self.active_players.insert(id, now);
            self.grants.track_position(id, pose.feet);
            self.drag_vehicle(id, pose.feet);
        }
        Ok(())
    }
}
