//! 提交：把差量写进状态，不可失败。

use crate::{EnvironmentStage, EnvironmentState};
use mw_runtime::action::Stage;

/// 提交差量。空差量不改修订；否则修订加一。天气标识非法的字段被忽略。
pub fn commit(state: &mut EnvironmentState, stage: &EnvironmentStage) {
    if stage.is_empty() {
        return;
    }
    state.env = stage.overlay(&state.env);
    if let Some(f) = stage.frozen {
        state.frozen = f;
    }
    state.rev = state.rev.saturating_add(1);
}
