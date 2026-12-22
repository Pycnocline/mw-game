//! 核对会话的收发统计：按消息分类，断线记成失败，没有漏登记的种类。

use mw_net::NetSession;

/// 会话断开重连过之后调用。
pub fn verify(session: &NetSession) {
    let seen = session.traffic().expect("会话已建立").take();
    for kind in ["chunks", "commands", "roster", "inventory"] {
        let t = seen[kind];
        assert!(
            t.requests > t.failed && t.sent > 0 && t.received > 0,
            "{kind} {t:?}"
        );
    }
    assert!(seen.values().any(|t| t.failed > 0));
    assert!(!seen.contains_key("other"), "有消息没登记名字：{seen:?}");
}
