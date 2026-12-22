//! 下单用的库存视图：要做的成品不能从现有库存里凑。

use std::collections::BTreeMap;

use mw_vault::media::Medium;
use mw_vault::vault::{Deposit, Stock};
use mw_vault::Key;

/// 对制作规划藏起一种资源的库存。
pub(super) struct Without<'a> {
    pub(super) inner: &'a mut dyn Stock,
    pub(super) hidden: Option<(Medium, Key)>,
}

impl Stock for Without<'_> {
    fn total(&self, medium: Medium, key: Key) -> u64 {
        if self.hidden == Some((medium, key)) {
            return 0;
        }
        self.inner.total(medium, key)
    }

    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        let mut out = self.inner.listing(medium);
        if let Some((_, key)) = self.hidden.filter(|h| h.0 == medium) {
            out.remove(&key);
        }
        out
    }

    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        self.inner.insert(medium, key, n)
    }

    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        if self.hidden == Some((medium, key)) {
            return 0;
        }
        self.inner.extract(medium, key, n)
    }

    fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        let mut out = self.inner.available();
        if let Some(h) = self.hidden {
            out.remove(&h);
        }
        out
    }
}
