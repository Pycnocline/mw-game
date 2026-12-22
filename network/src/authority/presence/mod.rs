//! 玩家位姿由模拟线程独占。未提交首个合法位置的租约不在任何可见名单内。
mod aboard;
mod lift;
mod logout;
mod motion;
#[cfg(test)]
mod stand;
mod transport;
mod way;

use super::{hash_ticket, state::AuthorityState, PlayerMove, PlayerPose, Presence, VisiblePlayer};
use anyhow::{anyhow, ensure, Context, Result};
pub(in crate::authority) use motion::clear;
use motion::{chunk, in_view, Budget};
use mw_session::PlayerId;
use mw_wire::MAX_VISIBLE_PLAYERS;
use std::collections::BTreeMap;
use tokio::sync::oneshot;

pub(crate) const PRESENCE_REQUEST: &[u8; 4] = b"MWV1";
const LEASE_MS: u64 = 3500;

pub(super) struct Query {
    ticket: [u8; 32],
    scope: crate::dimension::DimScope,
    input: PlayerMove,
    reply: oneshot::Sender<Result<Presence>>,
}

impl Query {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let res = st
            .in_dim(&self.scope.dim.clone(), |st| {
                st.update_presence(&self.ticket, &self.scope, self.input)
            })
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

#[derive(Default)]
pub(super) struct Players(BTreeMap<PlayerId, Entry>);

struct Entry {
    digest: [u8; 32],
    generation: u64,
    lease: u64,
    last_ms: u64,
    last_input: PlayerMove,
    pose: PlayerPose,
    published: bool,
    budget: Budget,
}

impl Players {
    /// 持有位姿租约的玩家。
    pub(in crate::authority) fn ids(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.0.keys().copied()
    }
}

impl AuthorityState {
    /// 仅使用通过服务端校验的脚底位置。未入场、过期或已撤权时不可用于授权。
    pub(super) fn player_position(&self, id: PlayerId) -> Option<[f32; 3]> {
        let entry = self.presence.0.get(&id)?;
        (entry.published && self.live(id, entry)).then(|| self.pose_now(id, entry).feet)
    }

    /// 在线且位置已通过校验的玩家与脚底位置，按玩家编号升序。选装玩法包按它找索敌与刷怪的对象。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(super) fn online_positions(&self) -> Vec<(PlayerId, [f32; 3])> {
        self.presence
            .0
            .iter()
            .filter(|(&id, e)| e.published && self.live(id, e))
            .map(|(&id, e)| (id, self.pose_now(id, e).feet))
            .collect()
    }

    fn live(&self, id: PlayerId, entry: &Entry) -> bool {
        let now = self.started.elapsed().as_millis() as u64;
        now.saturating_sub(entry.last_ms) < LEASE_MS
            && self.grants.still_visible(
                &entry.digest,
                id,
                entry.generation,
                chunk(self.pose_now(id, entry).feet),
            )
    }

    pub(super) fn leave(&mut self, id: PlayerId) {
        self.close_frequency_windows(id.0);
        self.presence.0.remove(&id);
        self.active_players.remove(&id);
        self.grants.clear_position(id);
    }

    pub(super) fn expire_players(&mut self) {
        let expired: Vec<_> = self
            .presence
            .0
            .iter()
            .filter_map(|(&id, p)| (!self.live(id, p)).then_some(id))
            .collect();
        for id in expired {
            self.note_logout(id);
            self.leave(id);
        }
    }

    fn visible(&self, id: PlayerId, ticket: &[u8; 32]) -> Vec<VisiblePlayer> {
        let Some(me) = self.player_position(id) else {
            return Vec::new();
        };
        // 不同维度的玩家互不可见，同坐标也不会串。
        let here = self.dims.current(id).dim;
        self.presence
            .0
            .iter()
            .filter_map(|(&other, p)| {
                if other == id
                    || !p.published
                    || !self.live(other, p)
                    || self.dims.current(other).dim != here
                {
                    return None;
                }
                let pose = self.pose_now(other, p);
                let target = chunk(pose.feet);
                if !in_view(chunk(me), target) {
                    return None;
                }
                self.grants.authorize(ticket, target)?;
                Some(VisiblePlayer {
                    id: other.0,
                    name: self.grants.shown_name(other),
                    pose,
                })
            })
            .take(MAX_VISIBLE_PLAYERS)
            .collect()
    }

    fn update_presence(
        &mut self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
        input: PlayerMove,
    ) -> Result<Presence> {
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
            ensure!(!self.presence.0.contains_key(&id), "player already joined");
            super::spawn::prepare_landing(self, ticket);
            let feet = super::spawn::landing_feet(self, ticket)?;
            ensure!(clear(self, ticket, feet, feet), "spawn unavailable");
            let pose = PlayerPose {
                feet,
                ..Default::default()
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
                },
            );
            return Ok(Presence {
                lease,
                sequence: 0,
                pose,
                players: Vec::new(),
            });
        }
        let p = self.presence.0.get(&id).context("expired presence")?;
        let lease = input.lease;
        let sequence = input.sequence;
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
            self.note_logout(id);
            self.leave(id);
            return Ok(Presence {
                lease,
                sequence,
                pose,
                players: Vec::new(),
            });
        };
        if input != p.last_input {
            let creative = self
                .players
                .state
                .core(id.0)
                .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
            let accepted = if p.pose.aboard.is_none() && proposed.aboard.is_none() {
                let (from, to) = (p.pose.feet, proposed.feet);
                p.budget
                    .consume(ms, from, to, creative)
                    .filter(|_| clear(self, ticket, from, to))
                    .filter(|_| aboard::beside(self, ticket, from, to, ms))
                    .or_else(|| {
                        // 升降台穿层：不沿途查碰撞，只核对两端与落点。
                        let hop = lift::lift_hop(self, from, to, proposed.lift)
                            && clear(self, ticket, to, to);
                        hop.then(|| p.budget.restart(ms))
                    })
                    .map(|budget| (proposed, budget))
            } else {
                aboard::step(self, ticket, (&p.pose, &p.budget), proposed, (ms, creative))
            };
            let p = self.presence.0.get_mut(&id).unwrap();
            p.last_input = input;
            p.last_ms = now;
            if let Some((mut pose, budget)) = accepted {
                // 方向只用于核对本次移动，不留在位姿里转发给别人。
                pose.lift = None;
                p.budget = budget;
                p.pose = pose;
                p.published = true;
                self.active_players.insert(id, now);
                self.grants.track_position(id, pose.feet);
                self.drag_vehicle(id, pose.feet);
            }
        }
        Ok(Presence {
            lease,
            sequence,
            pose: self.pose_now(id, &self.presence.0[&id]),
            players: self.visible(id, ticket),
        })
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_aboard;
#[cfg(test)]
mod tests_deck;
#[cfg(test)]
mod tests_walls;

impl AuthorityState {
    /// 乘载具的人走了，载具跟着走。
    fn drag_vehicle(&mut self, id: PlayerId, feet: [f32; 3]) {
        let under = [feet[0], feet[1] - mw_transport::BOAT_SEAT_UP, feet[2]];
        let wet = super::exec_vehicle::afloat(self, under);
        let railed = super::exec_vehicle::on_rail(self, under);
        self.wildlife.follow_rider(id.0, feet, |_| wet, |_| railed);
    }
}

impl AuthorityState {
    /// 传送只改变请求者本人的已验证位姿，未挂载或越界的落点一律拒绝。
    pub(super) fn teleport_player(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [f32; 3],
    ) -> bool {
        if self.player_position(id).is_none() || !clear(self, ticket, feet, feet) {
            return false;
        }
        let Some(player) = self.presence.0.get_mut(&id) else {
            return false;
        };
        player.pose.feet = feet;
        player.pose.aboard = None;
        player.budget = player.budget.restart(self.world.now_ms());
        self.grants.track_position(id, feet);
        true
    }
}
