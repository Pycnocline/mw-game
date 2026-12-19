//! 站点视图表及其自上次发布以来的改动记录，供 `refresh_snapshot` 原地更新上一版。

use super::{SiteChange, SiteViews};
use crate::BlockPos;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 运行时独占的当前视图表。每次写入都记下位置，发布时只回放这些位置。
pub(super) struct Views<V> {
    map: SiteViews<V>,
    touched: Vec<BlockPos>,
    /// 本次调度已结算并换了视图的站点，由调度结束时取走并发成批量通知。
    changes: Vec<SiteChange>,
}

impl<V> Views<V> {
    pub fn new() -> Self {
        Self {
            map: BTreeMap::new(),
            touched: Vec::new(),
            changes: Vec::new(),
        }
    }
    pub fn set(&mut self, pos: BlockPos, view: Arc<V>) {
        self.map.insert(pos, view);
        self.touched.push(pos);
    }
    /// 结算产生了新视图：写入并记入本次调度的变化列表。
    pub fn settled(&mut self, at_ms: u64, pos: BlockPos, view: Arc<V>) {
        self.set(pos, view);
        self.changes.push(SiteChange { at_ms, pos });
    }
    /// 取走本次调度累积的变化。
    pub fn take_changes(&mut self) -> Vec<SiteChange> {
        std::mem::take(&mut self.changes)
    }
    pub fn remove(&mut self, pos: BlockPos) {
        if self.map.remove(&pos).is_some() {
            self.touched.push(pos);
        }
    }
    /// 完整快照。外部拿到的副本与本表彼此独立。
    pub fn snapshot(&self) -> SiteViews<V> {
        self.map.clone()
    }
    /// 把自上次发布以来变化的位置回放到上一版。回放幂等，完整快照之后残留的记录无害。
    pub fn refresh(&mut self, previous: &mut SiteViews<V>) {
        for pos in self.touched.drain(..) {
            match self.map.get(&pos) {
                Some(view) => {
                    previous.insert(pos, Arc::clone(view));
                }
                None => {
                    previous.remove(&pos);
                }
            }
        }
    }
    /// 读档后的首次发布走完整快照，丢弃建表时累积的记录。
    pub fn settle(&mut self) {
        self.touched.clear();
    }
}
