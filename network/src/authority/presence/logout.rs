//! 记下线位置：下线、超时和存档边界时把玩家当前脚底位置记进所在维度，下次入场从这里开始。

use super::super::state::AuthorityState;
use super::APPROACH_LEASE_MS;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
    /// 登记一次仅由 `fetch_spawn` 打开的临时着陆视距，便于客户端中途断线时超时回收。
    pub(in crate::authority) fn note_approach(&mut self, id: PlayerId) {
        let now = self.started.elapsed().as_millis() as u64;
        self.presence.1.insert(id, now);
    }

    pub(in crate::authority) fn leave(&mut self, id: PlayerId) {
        self.close_frequency_windows(id.0);
        self.presence.0.remove(&id);
        self.presence.1.remove(&id);
        self.active_players.remove(&id);
        self.grants.clear_position(id);
    }

    pub(in crate::authority) fn expire_players(&mut self) {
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
        let now = self.started.elapsed().as_millis() as u64;
        let stale: Vec<_> = self
            .presence
            .1
            .iter()
            .filter_map(|(&id, &at)| {
                let joined = self.presence.0.contains_key(&id);
                (joined || now.saturating_sub(at) >= APPROACH_LEASE_MS).then_some((id, joined))
            })
            .collect();
        for (id, joined) in stale {
            self.presence.1.remove(&id);
            if !joined {
                self.grants.clear_position(id);
            }
        }
    }

    /// 记下 `id` 的当前位置；没有有效位置或与已记的相同则什么都不做。
    pub(in crate::authority) fn note_logout(&mut self, id: PlayerId) {
        let Some(entry) = self.presence.0.get(&id).filter(|e| e.published) else {
            return;
        };
        let feet = self.pose_now(id, entry).feet.map(f64::from);
        let dim = self.players.dimension(id).to_owned();
        if self.players.state.core(id.0).is_none()
            || self.players.remembered(id, &dim) == Some(feet)
        {
            return;
        }
        let now = self.started.elapsed().as_millis() as u64;
        let who = (id, OpId(0), now, Digest(0));
        // 日志写失败时保留旧的记录位置，不影响下线。
        if self.log_dimension(who, &dim, Some(feet), &[]).is_ok() {
            self.players.change_dimension(id, &dim, Some(feet));
        }
    }

    /// 给所有在线玩家记一次位置。
    pub(in crate::authority) fn note_positions(&mut self) {
        let ids: Vec<_> = self.presence.0.keys().copied().collect();
        for id in ids {
            self.note_logout(id);
        }
    }
}
