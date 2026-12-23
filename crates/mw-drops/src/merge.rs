//! 按原数组次序合并。每 64 堆用一个位图筛掉不可能相邻的项，命中后仍精确核对。
//! 列表很短或使用自定义大半径时直接顺序扫描。

use crate::{Drops, ItemDrop};
use mw_coord::Coord;

const WIDTH: usize = u64::BITS as usize;
const BINS: usize = 16;

#[derive(Clone, Default)]
struct Mask {
    items: [u64; BINS],
    axes: [[u64; BINS]; 3],
}

fn bin(x: f32) -> usize {
    // 每桶一格，半径小于一格的两点只可能在同桶或相邻桶。
    (x.floor() as Coord as usize) % BINS
}

impl Mask {
    fn add(&mut self, index: usize, d: &ItemDrop) {
        let bit = 1u64 << (index % WIDTH);
        self.items[d.item as usize % BINS] |= bit;
        for (axis, v) in self.axes.iter_mut().zip(d.pos) {
            let b = bin(v);
            axis[(b + BINS - 1) % BINS] |= bit;
            axis[b] |= bit;
            axis[(b + 1) % BINS] |= bit;
        }
    }

    fn near(&self, item: u32, at: [usize; 3]) -> u64 {
        self.items[item as usize % BINS]
            & self.axes[0][at[0]]
            & self.axes[1][at[1]]
            & self.axes[2][at[2]]
    }
}

impl Drops {
    pub(crate) fn merge(&mut self, max_stack: &dyn Fn(u32) -> u32) {
        self.merge_if(max_stack, None, &|_| true);
    }

    pub(crate) fn merge_if(
        &mut self,
        max_stack: &dyn Fn(u32) -> u32,
        loc: Option<&crate::DropLocation>,
        active: &dyn Fn([Coord; 3]) -> bool,
    ) {
        let radius2 = self.params.merge_radius * self.params.merge_radius;
        let is_active = |locs: &std::collections::BTreeMap<u64, crate::DropLocation>,
                         d: &ItemDrop| {
            let in_space = match loc {
                Some(want) => match locs.get(&d.id) {
                    Some(l) => l.same_space(want),
                    None => want.is_overworld(),
                },
                None => true,
            };
            in_space && active(d.pos.map(|v| (v.floor() as Coord).div_euclid(16)))
        };
        let mut pages = Vec::new();
        if self.list.len() >= 2 * WIDTH && radius2 < 1.0 {
            pages.resize(self.list.len().div_ceil(WIDTH), Mask::default());
            for (j, d) in self.list.iter().enumerate() {
                if is_active(&self.locs, d) {
                    pages[j / WIDTH].add(j, d);
                }
            }
        }

        let mut i = 0;
        while i + 1 < self.list.len() {
            let a = self.list[i];
            if !is_active(&self.locs, &a) {
                i += 1;
                continue;
            }
            let mut room = max_stack(a.item).saturating_sub(a.count);
            if pages.is_empty() {
                let mut j = i + 1;
                while room > 0 && j < self.list.len() {
                    if !is_active(&self.locs, &self.list[j])
                        || !self.combine(i, j, radius2, &mut room)
                    {
                        j += 1;
                    }
                }
            } else if room > 0 {
                let at = a.pos.map(bin);
                let start = (i + 1) / WIDTH;
                for (p, page) in pages.iter_mut().enumerate().skip(start) {
                    let base = p * WIDTH;
                    if room == 0 || base >= self.list.len() {
                        break;
                    }
                    let mut bits =
                        page.near(a.item, at) & (u64::MAX << (i + 1).saturating_sub(base));
                    while bits != 0 && room > 0 {
                        let j = base + bits.trailing_zeros() as usize;
                        if j >= self.list.len() {
                            break;
                        }
                        if !is_active(&self.locs, &self.list[j]) {
                            bits &= bits - 1;
                            continue;
                        }
                        // 尾项换入 j 后必须先在原位复查。旧位留在桶里至多多做一次精查。
                        if self.combine(i, j, radius2, &mut room) {
                            if let Some(moved) =
                                self.list.get(j).filter(|d| is_active(&self.locs, d))
                            {
                                page.add(j, moved);
                            }
                        } else {
                            bits &= bits - 1;
                        }
                    }
                }
            }
            i += 1;
        }
    }

    // 返回 true 表示 j 已移除，须继续检查换入该位置的堆。
    #[inline]
    fn combine(&mut self, i: usize, j: usize, radius2: f32, room: &mut u32) -> bool {
        let (a, b) = (self.list[i], self.list[j]);
        if a.item != b.item {
            return false;
        }
        let close = (0..3).map(|k| (a.pos[k] - b.pos[k]).powi(2)).sum::<f32>() <= radius2;
        if !close || self.data_of(a.id) != self.data_of(b.id) || !self.same_location(a.id, b.id) {
            return false;
        }
        let moved = (*room).min(b.count);
        self.list[i].count += moved;
        *room -= moved;
        self.list[i].delay = a.delay.max(b.delay);
        self.list[i].age = a.age.min(b.age);
        if moved == b.count {
            self.list.swap_remove(j);
            true
        } else {
            self.list[j].count -= moved;
            false
        }
    }
}
