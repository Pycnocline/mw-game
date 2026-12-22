//! 改单个电源或储能的出力优先级。

use super::Grid;

impl Grid {
    /// 设置电源的出力优先级（数值小的先出力）。值没变时不重建。
    pub fn set_source_priority(&mut self, source: usize, priority: u8) {
        if self.spec.sources[source].priority != priority {
            self.spec.sources[source].priority = priority;
            self.rebuild_after_edit();
        }
    }

    /// 设置储能的放电优先级（数值小的先放）。值没变时不重建。
    pub fn set_store_priority(&mut self, store: usize, priority: u8) {
        if self.spec.stores[store].priority != priority {
            self.spec.stores[store].priority = priority;
            self.rebuild_after_edit();
        }
    }
}
