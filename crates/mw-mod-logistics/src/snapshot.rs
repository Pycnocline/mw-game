//! 箱罐按坐标排序，线路按登记顺序发布。只更新上次发布后改动的快照条目。
use crate::system::{ChestEntry, ItemLinkEntry, LogisticsSystem, TankEntry};
use crate::{ChestDiag, ItemCount, LineView, LogisticsSnapshot, TankDiag};
use mw_logistics::belt::Segment;
use mw_world::BlockPos;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Changes {
    pub chests: BTreeSet<BlockPos>,
    pub tanks: BTreeSet<BlockPos>,
    pub lines: BTreeSet<usize>,
    pub fluid_moved: bool,
    pub rebuild: bool,
}

impl ChestEntry {
    fn view(&self, pos: BlockPos) -> ChestDiag {
        let mut view = ChestDiag {
            pos,
            slots: 0,
            total: 0,
            contents: Vec::new(),
            limit: self.stack_limit,
        };
        self.refresh(&mut view);
        view
    }

    fn refresh(&self, view: &mut ChestDiag) {
        let c = self.store.read().unwrap_or_else(|e| e.into_inner());
        view.slots = c.slots().len();
        view.total = c.total();
        view.contents.clear();
        view.contents.extend(c.slots().iter().map(|s| {
            s.map(|v| ItemCount {
                item: v.item,
                count: v.count,
            })
        }));
    }
}

impl TankEntry {
    fn view(&self, pos: BlockPos) -> TankDiag {
        let t = self.store.read().unwrap_or_else(|e| e.into_inner());
        TankDiag {
            pos,
            capacity: t.capacity(),
            contents: t.contents(),
        }
    }
}

impl ItemLinkEntry {
    fn view(&self) -> LineView {
        let spec = if self.fast {
            Segment::FAST
        } else {
            Segment::NORMAL
        };
        LineView {
            from: self.src_pos,
            to: self.dst_pos,
            ms: spec.service_ms * self.segs as u32,
            room: if self.link.line.entry_free() {
                spec.packet
            } else {
                0
            },
            whitelist: self.link.line.whitelist.clone(),
        }
    }
}

fn volume(t: &TankDiag) -> u64 {
    t.contents.map_or(0, |(_, n)| u64::from(n))
}

impl LogisticsSystem {
    fn fluid_in_transit(&self) -> u64 {
        self.fluid_links
            .iter()
            .map(|e| u64::from(e.link.line.in_transit()))
            .sum()
    }

    pub(super) fn full_snapshot(&self) -> LogisticsSnapshot {
        let chests: Vec<_> = self.chests.iter().map(|(&pos, c)| c.view(pos)).collect();
        let tanks: Vec<_> = self.tanks.iter().map(|(&pos, t)| t.view(pos)).collect();
        LogisticsSnapshot {
            now_ms: self.now_ms,
            chest_count: chests.len(),
            tank_count: tanks.len(),
            item_link_count: self.item_links.len(),
            lines: self.item_links.iter().map(ItemLinkEntry::view).collect(),
            fluid_link_count: self.fluid_links.len(),
            items_stored: chests.iter().map(|c| u64::from(c.total)).sum(),
            items_in_transit: self
                .item_links
                .iter()
                .map(|e| u64::from(e.link.line.in_transit()))
                .sum(),
            fluid_stored_ml: tanks.iter().map(volume).sum(),
            fluid_in_transit_ml: self.fluid_in_transit(),
            tag_count: self.tags.entries().count(),
            chests,
            tanks,
        }
    }

    pub(super) fn publish(&mut self, view: &mut LogisticsSnapshot) {
        let changes = std::mem::take(&mut self.changes);
        if changes.rebuild {
            *view = self.full_snapshot();
            return;
        }
        let update = |entry: &ChestEntry, old: &mut ChestDiag, total: &mut u64| {
            *total -= u64::from(old.total);
            entry.refresh(old);
            *total += u64::from(old.total);
        };
        // 同批交付覆盖多数箱子时，按相同坐标序合并，省去逐个二分查找。
        // 增添箱子或少数端点变化仍走稀疏更新。
        if view.chests.len() == self.chests.len() && changes.chests.len() > self.chests.len() / 2 {
            let mut dirty = changes.chests.iter().peekable();
            for ((pos, entry), old) in self.chests.iter().zip(&mut view.chests) {
                if dirty.next_if_eq(&pos).is_some() {
                    update(entry, old, &mut view.items_stored);
                }
            }
        } else {
            for pos in changes.chests {
                let entry = &self.chests[&pos];
                match view.chests.binary_search_by_key(&pos, |c| c.pos) {
                    Ok(i) => update(entry, &mut view.chests[i], &mut view.items_stored),
                    Err(i) => {
                        let chest = entry.view(pos);
                        view.items_stored += u64::from(chest.total);
                        view.chests.insert(i, chest);
                    }
                }
            }
        }
        for pos in changes.tanks {
            let entry = self.tanks[&pos].view(pos);
            view.fluid_stored_ml += volume(&entry);
            match view.tanks.binary_search_by_key(&pos, |t| t.pos) {
                Ok(i) => {
                    view.fluid_stored_ml -= volume(&view.tanks[i]);
                    view.tanks[i] = entry;
                }
                Err(i) => view.tanks.insert(i, entry),
            }
        }
        for i in changes.lines {
            let line = self.item_links[i].view();
            if i == view.lines.len() {
                view.lines.push(line);
            } else {
                view.lines[i] = line;
            }
        }
        if self.schedule.settled_ms.is_some() {
            view.items_in_transit = self.schedule.in_transit;
        }
        if changes.fluid_moved {
            view.fluid_in_transit_ml = self.fluid_in_transit();
        }
        view.now_ms = self.now_ms;
        view.chest_count = self.chests.len();
        view.tank_count = self.tanks.len();
        view.item_link_count = self.item_links.len();
        view.fluid_link_count = self.fluid_links.len();
        view.tag_count = self.tags.entries().count();
    }
}
