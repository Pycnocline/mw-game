//! 存档的开档提示、自动存档计时和存储访问。

use super::{Saving, AUTOSAVE_SECONDS};
use crate::saving_meta::SaveNotice;
use mw_save::DirStore;

impl Saving {
    /// 先发出开档提示，再取出新增的存储问题，不清空诊断列表。
    pub fn take_notices(&mut self) -> Vec<SaveNotice> {
        let mut notices = std::mem::take(&mut self.pending);
        let start = self.reported_problems;
        self.reported_problems = self.source.with_store(|s| {
            let all = s.problems();
            notices.extend(all.iter().skip(start).cloned().map(SaveNotice::ReadProblem));
            all.len()
        });
        notices
    }

    /// 累计时间，到了间隔返回 `true`。
    pub fn due(&mut self, dt: f32) -> bool {
        self.since += dt;
        self.since >= AUTOSAVE_SECONDS
    }

    /// 在存档存储上做一件事，如读档时还原工业状态。
    pub fn with_store<R>(&self, f: impl FnOnce(&mut DirStore) -> R) -> R {
        match &self.scope {
            None => self.source.with_store(f),
            Some(slug) => self.source.with_store(|s| s.in_dimension(slug, f)),
        }
    }
}
