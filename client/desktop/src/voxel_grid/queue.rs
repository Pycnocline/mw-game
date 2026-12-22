//! 等着读进体素网格的区块：改过的和还没读过的各排一队，轮流出队，谁也饿不着谁。

use std::collections::{BTreeSet, VecDeque};

type Key = [i32; 3];

#[derive(Default)]
pub(super) struct Queue {
    /// 网格里已有、内容变了的。
    changed: VecDeque<Key>,
    /// 网格里还没有的。
    fresh: VecDeque<Key>,
    /// 两队里仍然有效的键。撤掉的键留在队里，出队时跳过。
    valid: BTreeSet<Key>,
    /// 上一个出队的是改过的。
    changed_last: bool,
}

impl Queue {
    /// 排队。`known` 表示网格里已有它的旧内容。已经在队里时返回 `false`。
    pub fn push(&mut self, key: Key, known: bool) -> bool {
        let new = self.valid.insert(key);
        if new && known {
            self.changed.push_back(key);
        } else if new {
            self.fresh.push_back(key);
        }
        new
    }

    /// 不用读了。原来在队里时返回 `true`。
    pub fn cancel(&mut self, key: Key) -> bool {
        self.valid.remove(&key)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Key> {
        self.valid.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.valid.is_empty()
    }

    /// 两队轮流出，各自先进先出。
    pub fn pop(&mut self) -> Option<Key> {
        loop {
            let changed_first = !self.changed_last;
            let (first, second) = if changed_first {
                (&mut self.changed, &mut self.fresh)
            } else {
                (&mut self.fresh, &mut self.changed)
            };
            let (key, from_first) = match first.pop_front() {
                Some(key) => (key, true),
                None => (second.pop_front()?, false),
            };
            if self.valid.remove(&key) {
                self.changed_last = from_first == changed_first;
                return Some(key);
            }
        }
    }

    /// 没读过的按到 `center` 的远近重排，顺便扔掉撤销的键。
    pub fn sort(&mut self, center: Key) {
        let valid = &self.valid;
        self.fresh.retain(|k| valid.contains(k));
        self.changed.retain(|k| valid.contains(k));
        let away = |k: &Key| (0..3).map(|i| (k[i] - center[i]).pow(2)).sum::<i32>();
        self.fresh.make_contiguous().sort_by_key(away);
        // 撤掉又排回来的键会有两份。
        let mut seen = BTreeSet::new();
        self.fresh.retain(|k| seen.insert(*k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_chunks_never_starve_the_unread_ones() {
        let mut q = Queue::default();
        for x in 0..4 {
            q.push([x, 0, 0], false);
        }
        let mut read = 0;
        for _ in 0..8 {
            q.push([9, 0, 0], true);
            read += i32::from(q.pop().is_some_and(|k| k[0] != 9));
        }
        assert_eq!(read, 4);
    }

    #[test]
    fn moving_reads_the_nearest_first_and_forgets_cancelled_ones() {
        let mut q = Queue::default();
        for x in [5, 1, 3] {
            assert!(q.push([x, 0, 0], false));
        }
        assert!(!q.push([1, 0, 0], false), "排过了");
        assert!(q.cancel([3, 0, 0]));
        assert!(q.push([3, 0, 0], false));
        assert!(q.cancel([1, 0, 0]));
        q.sort([4, 0, 0]);
        assert_eq!([q.pop(), q.pop()].map(|k| k.unwrap()[0]), [5, 3]);
        assert!(q.is_empty() && q.pop().is_none());
    }
}
