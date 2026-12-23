//! 玩家位姿由模拟线程独占。未提交首个合法位置的租约不在任何可见名单内。
mod aboard;
mod adopt;
mod apply;
mod held;
mod lift;
mod logout;
mod motion;
mod path;
mod persist;
mod physics;
mod riding;
#[cfg(test)]
mod stand;
pub(super) mod stats;
mod transport;
mod way;

use mw_wire::{MotionMode, MoveMeta};
pub(in crate::authority) use persist::{
    load_all as load_saved, save_all as save_saved, SavedPresence,
};
pub use stats::MoveRejectCounts;
use std::sync::Arc;

use super::{
    hash_ticket, state::AuthorityState, PlayerMove, PlayerPath, PlayerPose, Presence, VisiblePlayer,
};
use anyhow::Result;
pub(in crate::authority) use motion::{chunk as chunk_of, clear, TerrainView};
use motion::{chunk, in_view, Budget};
use mw_session::PlayerId;
use mw_wire::MAX_VISIBLE_PLAYERS;
use std::collections::BTreeMap;
use tokio::sync::oneshot;

pub(crate) const PRESENCE_REQUEST: &[u8; 4] = b"MWV1";
const LEASE_MS: u64 = 3500;
/// 仅完成 `fetch_spawn` 预热、尚未建立位姿租约的着陆窗口最长保留时间，超时自动回收。
pub(super) const APPROACH_LEASE_MS: u64 = 15_000;

pub(super) struct Query {
    ticket: [u8; 32],
    scope: crate::dimension::DimScope,
    input: Report,
    reply: oneshot::Sender<Result<(Presence, Option<MoveMeta>)>>,
}

impl Query {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let res = st
            .in_dim(&self.scope.dim.clone(), |st| match self.input {
                Report::Point(input, meta) => {
                    st.update_presence_ext(&self.ticket, &self.scope, input, meta.as_ref())
                }
                Report::Path(path, meta) => {
                    st.follow_path_ext(&self.ticket, &self.scope, &path, meta.as_ref())
                }
            })
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

/// 客户端报上来的位置：只有一个点，或上次确认以来走过的整段路。
pub(super) enum Report {
    /// 入场、离开，或只报此刻在哪，可附运动元数据。
    Point(PlayerMove, Option<MoveMeta>),
    Path(PlayerPath, Option<MoveMeta>),
}

#[derive(Default)]
pub(super) struct Players(
    BTreeMap<PlayerId, Entry>,
    BTreeMap<PlayerId, u64>,
    pub(super) Arc<stats::RejectCounters>,
    /// `/fly` 与 `/speed` 放宽的移动上限，重新入场时清掉。
    pub(in crate::authority) BTreeMap<PlayerId, mw_cheats::Motion>,
);

struct Entry {
    digest: [u8; 32],
    generation: u64,
    lease: u64,
    last_ms: u64,
    last_input: PlayerMove,
    pose: PlayerPose,
    published: bool,
    budget: Budget,
    told: held::Told,
    walk: path::Walk,
    rel_vel: [f32; 3],
    last_time_ms: u64,
    version: u64,
    mode: MotionMode,
}

impl Players {
    /// 读取累计的移动核对拒绝计数。
    #[cfg(test)]
    pub(in crate::authority) fn reject_counts(&self) -> MoveRejectCounts {
        self.2.snapshot()
    }

    /// 持有位姿租约的玩家。
    pub(in crate::authority) fn ids(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.0.keys().copied()
    }

    /// 当前持有位姿租约的玩家数量。
    pub(in crate::authority) fn len(&self) -> usize {
        self.0.len()
    }

    /// 玩家是否已建立位姿租约。
    pub(in crate::authority) fn has_lease(&self, id: PlayerId) -> bool {
        self.0.contains_key(&id)
    }

    /// 供受力结算更新在线玩家相对速度与轨迹修订号。
    pub(in crate::authority) fn add_rel_vel(&mut self, id: PlayerId, delta: [f64; 3]) {
        if let Some(entry) = self.0.get_mut(&id) {
            for (v, &dv) in entry.rel_vel.iter_mut().zip(&delta) {
                *v = (*v + dv as f32).clamp(-mw_wire::MAX_REL_SPEED, mw_wire::MAX_REL_SPEED);
            }
            entry.version = entry.version.saturating_add(1);
        }
    }
}

impl AuthorityState {
    /// 仅使用通过服务端校验的脚底位置。未入场、过期或已撤权时不可用于授权。
    pub(super) fn player_position(&self, id: PlayerId) -> Option<[f32; 3]> {
        let entry = self.presence.0.get(&id)?;
        (entry.published && self.live(id, entry)).then(|| self.pose_now(id, entry).feet)
    }

    /// 仅使用通过服务端校验的完整位姿（含朝向 `yaw` / `pitch`）。
    pub(super) fn player_pose(&self, id: PlayerId) -> Option<PlayerPose> {
        let entry = self.presence.0.get(&id)?;
        (entry.published && self.live(id, entry)).then(|| self.pose_now(id, entry))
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
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_aboard;
#[cfg(test)]
mod tests_connected;
#[cfg(test)]
mod tests_deck;
#[cfg(test)]
mod tests_frame_accel;
#[cfg(test)]
mod tests_limit;
#[cfg(test)]
mod tests_passive;
#[cfg(test)]
mod tests_path;
#[cfg(test)]
mod tests_physics;
#[cfg(test)]
mod tests_scenarios;
#[cfg(test)]
mod tests_walls;
#[cfg(test)]
mod tests_wiring;

impl AuthorityState {
    /// 传送只改变请求者本人的已验证位姿，未挂载或越界的落点一律拒绝。
    pub(super) fn teleport_player(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [f32; 3],
    ) -> bool {
        if self.player_position(id).is_none()
            || !mw_world::pos_in_horizontal_f32(feet)
            || !clear(self, ticket, feet, feet)
        {
            return false;
        }
        let Some(player) = self.presence.0.get_mut(&id) else {
            return false;
        };
        player.pose.feet = feet;
        player.pose.aboard = None;
        player.budget = player.budget.restart(self.world.now_ms());
        player.rel_vel = [0.0; 3];
        player.mode = MotionMode::Passive;
        player.last_time_ms = self.world.now_ms();
        player.version = player.version.saturating_add(1);
        player.walk.turn_away();
        self.grants.track_position(id, feet);
        self.reconcile_residency();
        true
    }
}
