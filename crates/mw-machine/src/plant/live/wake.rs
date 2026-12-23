//! 每 64 个连续编号共享一组通知。只记被修改的编号，不持有设备，也不按历史最大编号分配。
use super::{Schedule, ROWS};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Bits {
    changed: AtomicU64,
    exposed: AtomicU64,
}

#[derive(Default)]
pub(in crate::plant) struct Watches(BTreeMap<usize, (usize, Arc<Bits>)>);

pub(crate) struct Notice {
    group: Arc<Bits>,
    bit: u64,
}

impl Notice {
    pub(crate) fn changed(&self) {
        self.group.changed.fetch_or(self.bit, Ordering::Release);
    }
}

impl Watches {
    pub(in crate::plant) fn add(&mut self, id: usize) {
        self.0.entry(id / 64).or_default().0 += 1;
    }

    pub(in crate::plant) fn remove(&mut self, id: usize) {
        let key = id / 64;
        let (count, group) = self.0.get_mut(&key).unwrap();
        *count -= 1;
        group
            .exposed
            .fetch_and(!(1 << (id % 64)), Ordering::Relaxed);
        if *count == 0 {
            self.0.remove(&key);
        }
    }

    pub(in crate::plant) fn notice(&self, id: usize) -> Notice {
        Notice {
            group: self.0[&(id / 64)].1.clone(),
            bit: 1 << (id % 64),
        }
    }

    /// 这台机器有没有裸句柄在外。
    pub(in crate::plant) fn is_exposed(&self, id: usize) -> bool {
        let notice = self.notice(id);
        notice.group.exposed.load(Ordering::Relaxed) & notice.bit != 0
    }

    // 不受控的写句柄可留到任何一帧，故这一行直到拆除都要复查。
    pub(in crate::plant) fn expose(&self, id: usize) {
        let notice = self.notice(id);
        notice.group.exposed.fetch_or(notice.bit, Ordering::Relaxed);
        notice.changed();
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Rows([u64; ROWS / 64]);

impl Rows {
    pub fn set(&mut self, i: usize, value: bool) {
        let bit = 1 << (i % 64);
        if value {
            self.0[i / 64] |= bit;
        } else {
            self.0[i / 64] &= !bit;
        }
    }

    pub fn count(self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }

    pub fn except(mut self, other: Self) -> Self {
        for (bits, skip) in self.0.iter_mut().zip(other.0) {
            *bits &= !skip;
        }
        self
    }

    pub fn has(&self, i: usize) -> bool {
        self.0[i / 64] & (1 << (i % 64)) != 0
    }

    pub fn iter(self) -> impl Iterator<Item = usize> {
        self.0
            .into_iter()
            .enumerate()
            .flat_map(|(index, mut bits)| {
                std::iter::from_fn(move || {
                    if bits == 0 {
                        return None;
                    }
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    Some(index * 64 + i)
                })
            })
    }
}

impl Schedule {
    pub(super) fn wake(&mut self, watches: &Watches, rebuild: bool) {
        for (&word, (_, group)) in &watches.0 {
            if !rebuild && group.changed.load(Ordering::Acquire) == 0 {
                continue;
            }
            let mut changed = group.changed.swap(0, Ordering::Acquire);
            let exposed = group.exposed.load(Ordering::Relaxed);
            if rebuild {
                changed |= exposed;
            }
            while changed != 0 {
                let offset = changed.trailing_zeros() as usize;
                changed &= changed - 1;
                let id = word * 64 + offset;
                let (p, i) = if self.rows == self.next_id {
                    (id / ROWS, id % ROWS)
                } else {
                    let p = self
                        .pages
                        .partition_point(|page| *page.ids.last().unwrap() < id);
                    let Some(page) = self.pages.get(p) else {
                        continue;
                    };
                    let Ok(i) = page.ids.binary_search(&id) else {
                        continue;
                    };
                    (p, i)
                };
                self.pages[p].wake(i, exposed & (1 << offset) != 0);
            }
        }
    }
}
