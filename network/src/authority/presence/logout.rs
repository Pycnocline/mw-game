//! 记下线位置：下线、超时和存档边界时把玩家当前脚底位置记进所在维度，下次入场从这里开始。

use super::super::state::AuthorityState;
use mw_session::{Digest, OpId, PlayerId};

impl AuthorityState {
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
