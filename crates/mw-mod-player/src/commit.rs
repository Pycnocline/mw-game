//! 提交：把已核对的差量写进状态，不可失败。

use crate::diff::overlay;
use crate::{PlayerStage, PlayersState};

/// 提交差量。对已核对的修订不可失败：不在场的玩家与无法还原的记录被跳过，
/// 空写入不改修订。每个被写入的玩家修订加一，并记下 `now_ms`。
///
/// 差量是绝对写入，同一差量重复提交结果相同，但修订会再加一，
/// 重放保护由修订核对负责。
pub fn commit(state: &mut PlayersState, stage: PlayerStage, now_ms: u64) {
    let reg = state.reg.clone();
    for (id, w) in stage.players {
        let Some(entry) = state.entries.get_mut(&id) else {
            continue;
        };
        if w.is_empty() {
            continue;
        }
        overlay(&reg, &mut entry.core, &w);
        entry.rev += 1;
        entry.updated_ms = now_ms;
    }
}
