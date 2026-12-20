//! 提交：把已核对的差量写进状态，不可失败。

use crate::{ActorsStage, ActorsState};
use std::collections::BTreeSet;

/// 提交差量：台账与时钟取绝对值，域修订加一，事件涉及的实体修订各加一，
/// 事件入队等待下一刻发出。空差量不改任何东西。
///
/// 重放保护由修订核对负责；同一差量重复提交内容相同，但修订会再加一。
pub fn commit(state: &mut ActorsState, stage: ActorsStage) {
    let Some((book, clock)) = stage.after else {
        return;
    };
    state.book = book;
    state.clock_ms = clock;
    state.rev += 1;
    let ids: BTreeSet<u64> = stage.events.iter().map(|e| e.id()).collect();
    for id in ids {
        *state.entity_revs.entry(id).or_insert(0) += 1;
    }
    state.pending.extend(stage.events);
}
