//! 切网与读者名单。
//!
//! 拆线后从断口各侧同时向外搜，两侧碰头就合并；只剩一侧没搜完时它留作原网，搜完的各侧另立新网。
//! 所以代价取决于较小的那几侧，而不是整张网。

use crate::cells::{next, Slot, FACES};
use crate::{net_ref, Cell, Circuit, NONE};
use std::collections::{BTreeMap, VecDeque};

/// 一侧搜到的格子，兼作待展开队列：`next` 之前的已展开。
struct Side {
    id: u32,
    cells: Vec<Cell>,
    next: usize,
    /// 并入了哪一侧，没并时是自己。
    up: usize,
}

fn root(sides: &mut [Side], mut i: usize) -> usize {
    while sides[i].up != i {
        sides[i].up = sides[sides[i].up].up;
        i = sides[i].up;
    }
    i
}

impl Circuit {
    /// `net` 刚拆掉 `cut` 这些格（已从表里清空），把断开的部分分成新网。
    ///
    /// 各侧搜到的格子当场改用临时网号，所以不必另记访问过哪些格。
    pub(crate) fn split(&mut self, net: u32, cut: &[Cell], relink: &mut Vec<Cell>) {
        let (color, level) = {
            let old = &self.nets[net as usize];
            (old.color, self.value[net_ref(net) as usize])
        };
        let mut sides: Vec<Side> = Vec::new();
        let mut owner: BTreeMap<u32, usize> = BTreeMap::new();
        for &c in cut {
            for f in 0..FACES.len() {
                let at = next(c, f);
                if self.cells.get(at) == Slot::Wire(net) {
                    let id = self.new_net(color, level);
                    owner.insert(id, sides.len());
                    self.cells.set(at, Slot::Wire(id));
                    sides.push(Side {
                        id,
                        cells: vec![at],
                        next: 0,
                        up: sides.len(),
                    });
                }
            }
        }
        // 每组只有当家的一侧在轮转里；并入的一侧留在组员名单中，它没展开完的格子接着展开。
        let mut group: Vec<Vec<usize>> = (0..sides.len()).map(|i| vec![i]).collect();
        let mut turn: VecDeque<usize> = (0..sides.len()).collect();
        let mut done = vec![false; sides.len()];
        while turn.len() > 1 {
            let Some(home) = turn.pop_front() else { break };
            if sides[home].up != home {
                continue;
            }
            while let Some(&last) = group[home].last() {
                if group[home].len() > 1 && sides[last].next == sides[last].cells.len() {
                    group[home].pop();
                } else {
                    break;
                }
            }
            let i = group[home][group[home].len() - 1];
            let Some(&c) = sides[i].cells.get(sides[i].next) else {
                done[home] = true;
                continue;
            };
            sides[i].next += 1;
            for f in 0..FACES.len() {
                let at = next(c, f);
                let Slot::Wire(id) = self.cells.get(at) else {
                    continue;
                };
                if id == net {
                    self.cells.set(at, Slot::Wire(sides[i].id));
                    sides[i].cells.push(at);
                } else if let Some(&j) = owner.get(&id).filter(|_| id != sides[i].id) {
                    let j = root(&mut sides, j);
                    if j != home {
                        sides[j].up = home;
                        // 短名单并进长名单；正在展开的那一侧始终留在末尾。
                        let mut more = std::mem::take(&mut group[j]);
                        let mine = &mut group[home];
                        let last = mine.pop();
                        if more.len() > mine.len() {
                            std::mem::swap(mine, &mut more);
                        }
                        mine.append(&mut more);
                        mine.extend(last);
                    }
                }
            }
            turn.push_back(home);
        }
        // 搜完的各组自立新网，其余格子还给原网。
        for i in 0..sides.len() {
            let home = root(&mut sides, i);
            let to = if done[home] { sides[home].id } else { net };
            let cells = std::mem::take(&mut sides[i].cells);
            if to != net {
                self.nets[to as usize].cells += cells.len() as u32;
                self.nets[net as usize].cells -= cells.len() as u32;
                self.touch(to);
            }
            for &c in &cells {
                if to != sides[i].id {
                    self.cells.set(c, Slot::Wire(to));
                }
                for f in 0..FACES.len() {
                    let at = next(c, f);
                    if to != net
                        && matches!(
                            self.cells.get(at),
                            Slot::Driver(_) | Slot::Sink(_) | Slot::Port(_)
                        )
                    {
                        relink.push(at);
                    }
                }
            }
            // 没用上的临时网号由后面的回收处理。
            self.retire(sides[i].id);
        }
    }

    /// 读者 `reader` 从 `old` 改读 `new`。旧名单不逐个删，过期太多时一次清掉。
    pub(crate) fn resubscribe(&mut self, old: u32, new: u32, reader: u32) {
        if old == new {
            return;
        }
        if old != NONE {
            let r = self.readers_mut(old);
            r.live = r.live.saturating_sub(1);
            if r.list.len() > 32 && r.list.len() > 4 * r.live as usize {
                self.compact(old);
            }
        }
        if new != NONE {
            let r = self.readers_mut(new);
            r.list.push(reader);
            r.live += 1;
        }
    }

    fn readers_mut(&mut self, r: u32) -> &mut crate::Readers {
        let i = (r >> 1) as usize;
        if r & 1 == 1 {
            &mut self.drivers.readers[i]
        } else {
            &mut self.nets[i].readers
        }
    }

    fn compact(&mut self, of: u32) {
        let mut list = std::mem::take(&mut self.readers_mut(of).list);
        list.sort_unstable();
        list.dedup();
        list.retain(|&r| {
            let i = (r >> 1) as usize;
            if r & 1 == 1 {
                self.sinks.used[i] && self.sinks.input[i].contains(&of)
            } else {
                self.drivers.input[i].contains(&of)
            }
        });
        self.readers_mut(of).list = list;
    }

    /// 网可能已没有成员。它的驱动与读者都在待重连名单里，编号留到重连后再回收。
    pub(crate) fn retire(&mut self, net: u32) {
        self.retired.push(net);
    }

    /// 回收没有成员的网。
    pub(crate) fn free_empty_nets(&mut self, mut candidates: Vec<u32>) {
        candidates.append(&mut self.retired);
        candidates.sort_unstable();
        candidates.dedup();
        for n in candidates {
            if self.nets[n as usize].cells == 0 {
                self.nets[n as usize].readers = Default::default();
                self.net_free.push(n);
            }
        }
    }
}
