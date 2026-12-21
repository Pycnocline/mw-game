//! 按提交序号排列的队列。绝大多数操作发生在两端。

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};

/// 请求标识的固定散列。标识是游戏内编号，不需要抗碰撞攻击。
#[derive(Clone, Copy, Default)]
pub(crate) struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    fn write_u64(&mut self, v: u64) {
        let x = (self.0 ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = x ^ (x >> 32);
    }
}

pub(crate) type KeyMap<V> = HashMap<u64, V, BuildHasherDefault<KeyHasher>>;

#[derive(Clone, Copy)]
pub(crate) struct Item {
    pub seq: u64,
    pub key: u64,
    pub left: u32,
    pub slot: bool,
    /// 提交时的刻号，用于“最久等了多久”。
    pub since: u64,
    /// 本刻已得到的份数及其刻号。
    pub given: (u64, u32),
}

#[derive(Clone, Default)]
pub(crate) struct Fifo(VecDeque<Item>);

impl Fifo {
    fn position(&self, seq: u64) -> Result<usize, usize> {
        self.0.binary_search_by_key(&seq, |i| i.seq)
    }

    /// 放到序号对应的位置。序号已存在时返回 `false`。
    pub fn insert(&mut self, item: Item) -> bool {
        if self.0.back().is_none_or(|last| last.seq < item.seq) {
            self.0.push_back(item);
            return true;
        }
        match self.position(item.seq) {
            Ok(_) => false,
            Err(at) => {
                self.0.insert(at, item);
                true
            }
        }
    }

    pub fn get(&self, seq: u64) -> Option<&Item> {
        self.position(seq).ok().map(|i| &self.0[i])
    }

    pub fn remove(&mut self, seq: u64) -> Option<Item> {
        let at = self.position(seq).ok()?;
        self.0.remove(at)
    }

    pub fn at(&self, index: usize) -> Option<&Item> {
        self.0.get(index)
    }

    pub fn at_mut(&mut self, index: usize) -> &mut Item {
        &mut self.0[index]
    }

    pub fn remove_at(&mut self, index: usize) -> Item {
        self.0.remove(index).expect("index in range")
    }

    pub fn front(&self) -> Option<&Item> {
        self.0.front()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.0.iter()
    }
}
