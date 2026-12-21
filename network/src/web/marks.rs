//! 路标图层：权威线程整份替换，网关线程按账户读。
//!
//! 只是权威路标域的一份副本，不落盘；重启后由权威线程从路标域重新发布。

use std::collections::BTreeMap;
use std::sync::RwLock;

/// 一个路标标记：名字与方块坐标 `(x, z)`。
pub type Mark = (String, i32, i32);

/// 各账户主世界的路标。
#[derive(Default)]
pub struct MarkStore(RwLock<BTreeMap<u64, Vec<Mark>>>);

impl MarkStore {
    /// 整份替换。
    pub fn set(&self, marks: BTreeMap<u64, Vec<Mark>>) {
        if let Ok(mut m) = self.0.write() {
            *m = marks;
        }
    }

    /// 某账户自己的路标。
    pub fn of(&self, account: u64) -> Vec<Mark> {
        self.0
            .read()
            .ok()
            .and_then(|m| m.get(&account).cloned())
            .unwrap_or_default()
    }
}
