//! 全部空间的登记表。
use crate::space::{Space, Wrap};
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;

/// 空间编号。删掉的编号不再使用，存档里保持不变。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpaceKey(pub u32);

/// 一个存档里的全部附着空间。
#[derive(Default)]
pub struct Spaces {
    pub(crate) all: BTreeMap<SpaceKey, Space>,
    pub(crate) next: u32,
    /// 页修订的计数，只增不减，保证内容变过的页修订一定不同。
    pub(crate) revision: u64,
}

impl Spaces {
    /// 没有任何空间。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 新建一个空的空间。大环给出首尾相接的尺寸，载具传 `None`。
    ///
    /// # Panics
    ///
    /// 编号用尽（四十多亿个）时。
    pub fn create(&mut self, wrap: Option<Wrap>) -> SpaceKey {
        let key = SpaceKey(self.next);
        self.next = self.next.checked_add(1).expect("空间编号用尽");
        self.all.insert(key, Space::new(wrap));
        key
    }

    /// 按给定的编号放进一个空间，已有的被换掉。联机时编号由服务端定。
    pub fn put(&mut self, key: SpaceKey, space: Space) {
        self.next = self.next.max(key.0.saturating_add(1));
        self.all.insert(key, space);
    }

    /// 按原来的编号放回一个普通空间，已有的整个换掉。重放日志用，平时新建用 [`Self::create`]。
    pub fn restore(&mut self, key: SpaceKey, cells: &[(BlockPos, BlockId)], note: Vec<u8>) {
        let mut space = Space::new(None);
        for &(at, block) in cells {
            space.set(at, block);
        }
        space.set_note(note);
        self.all.insert(key, space);
        self.next = self.next.max(key.0.saturating_add(1));
    }

    /// 删掉一个空间，连同里面的方块。
    pub fn remove(&mut self, key: SpaceKey) -> Option<Space> {
        self.all.remove(&key)
    }

    /// 查一个空间。
    #[must_use]
    pub fn get(&self, key: SpaceKey) -> Option<&Space> {
        self.all.get(&key)
    }

    /// 该编号是否曾分配并被合法拆除（不同于从未存在过的编号）。
    #[must_use]
    pub fn is_removed(&self, key: SpaceKey) -> bool {
        key.0 < self.next && !self.all.contains_key(&key)
    }

    /// 下一个将要分配的空间编号上限。
    #[must_use]
    pub fn next_key(&self) -> u32 {
        self.next
    }

    /// 改一个空间。
    pub fn get_mut(&mut self, key: SpaceKey) -> Option<&mut Space> {
        self.all.get_mut(&key)
    }

    /// 全部空间，按编号升序。
    pub fn iter(&self) -> impl Iterator<Item = (SpaceKey, &Space)> {
        self.all.iter().map(|(k, s)| (*k, s))
    }
}
