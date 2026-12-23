//! 名单页到代码编辑的入口。代码窗口由外壳画，这里只决定有没有按钮、怎么转过去。

use super::ListScreen;
use crate::action::UiAction;
use crate::draw::Rect;
use crate::theme::*;

impl ListScreen {
    pub(crate) fn allow_code(&mut self) {
        self.code = true;
    }

    /// 应用现有改动，再让外壳打开 `row` 的代码编辑。
    pub(in super::super) fn apply_and_code(&mut self, row: usize) -> Vec<UiAction> {
        let mut actions = self.apply();
        if let Some(UiAction::ApplyLists(choice)) = actions.first_mut() {
            choice.code = Some(row);
        }
        actions
    }

    /// 编辑器底部的确定、写代码、删除、返回；不能写代码时那一个没有大小。
    pub(super) fn editor_buttons(&self, x: f32, y: f32, inner: f32) -> [Rect; 4] {
        let count = if self.code { 4.0 } else { 3.0 };
        let each = (inner - (count - 1.0) * PAD) / count;
        let at = |n: f32| Rect::new(x + n * (each + PAD), y, each, 26.0);
        if self.code {
            [at(0.0), at(1.0), at(2.0), at(3.0)]
        } else {
            [at(0.0), Rect::new(0.0, 0.0, 0.0, 0.0), at(1.0), at(2.0)]
        }
    }
}
