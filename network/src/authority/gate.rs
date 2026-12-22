//! 放置前置条件：取服务端的规则来源；被拒时用系统公告告诉玩家缺什么。

use super::state::AuthorityState;

impl AuthorityState {
    /// 当前放置规则的副本；没装工厂线或玩法包时为 `None`，即不设限。
    pub(super) fn place_rules(&self) -> Option<mw_packs::PlaceRules> {
        self.factory.as_ref().and_then(|f| f.place_rules()).cloned()
    }

    /// 放置被前置条件挡下时发一条系统公告。研究是全队共享的，公开无妨。
    pub(super) fn notice_blocked(&mut self, why: &str) {
        let _ = self.chat.system_notice(format!("放置被拒绝：{why}"));
    }
}
