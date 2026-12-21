//! 分叉管网上的过滤管、限量管和抽取管：重建后把设置落到树的各段。
//!
//! - 过滤：只作用于根段（源端那一段）的入口，取根段里最先扫到的有名单的格子。分支段不接收过滤：
//!   岔口已按名单选好出口，出口线再拒收就会卡住岔口。分支要分拣请用分拣管名单。
//! - 限量：段里的限量管给这一段的线设上限（多个取最小）。出口段的上限连目标里已有的数量一起算，
//!   某个物品到顶的出口对岔口来说是忙的，货改走别的出口，没有出口收时留在岔口里。
//!   根段的限量只数根段自己的在途货，因为根段的另一头是岔口。
//! - 抽取：根段第一格是抽取管时，根线不再自己取货，改由旁边的手摇柄、发条盒或小型动力机驱动；
//!   泵的名单跟着根段过滤。发条状态与直链共用 `pipes_drives` 域，键是抽取管的位置。

use super::drive::{state_of, DriveState, CLOCKWORK};
use super::*;
use mw_logistics::conduit::Part;
use mw_logistics::pump::{Drive, MAX_TURNS};
use mw_logistics::tree_link::TreeLink;

fn head_of(run: &trees::TreeRun) -> Option<BlockPos> {
    run.tree
        .segments
        .iter()
        .find(|s| s.from == mw_logistics::net_tree::Start::Root)?
        .cells
        .first()
        .copied()
}

impl Pipes {
    /// 重建后把过滤、限量和泵落到每棵树上。
    pub(super) fn apply_tree_settings(&mut self, factory: &Factory) {
        let now = factory.plant.now_ms();
        let mut slots = Vec::new();
        let mut set = self.trees.set.write().unwrap_or_else(|e| e.into_inner());
        for (run, link) in self.trees.runs.iter().zip(set.items.iter_mut()) {
            let root = run
                .tree
                .segments
                .iter()
                .position(|s| s.from == mw_logistics::net_tree::Start::Root);
            if let Some(seg) = root.map(|i| &run.tree.segments[i]) {
                link.set_root_filter(
                    seg.cells
                        .iter()
                        .find_map(|c| self.filters.get(c))
                        .cloned()
                        .unwrap_or_default(),
                );
            }
            for (i, seg) in run.tree.segments.iter().enumerate() {
                let cap = seg.cells.iter().filter_map(|c| self.limits.get(c)).min();
                link.set_limit(i, cap.copied());
            }
            let head = head_of(run);
            let want = head.and_then(|h| self.pump_at(h, now));
            let same = want.as_ref().map(|p| std::mem::discriminant(&p.drive))
                == link.pump().map(|p| std::mem::discriminant(&p.drive));
            let motor = head.and_then(|h| self.motor_at(h, factory));
            if !same {
                link.set_pump(want, motor.map(|(m, _)| m));
            } else if let Some(m) = link.motor_mut() {
                if let Some((fresh, _)) = motor {
                    *m = fresh;
                }
            }
            slots.push(motor.map(|(_, i)| i));
        }
        drop(set);
        *self
            .motors
            .tree_slots
            .write()
            .unwrap_or_else(|e| e.into_inner()) = slots;
    }

    /// 旧树的泵状态记到驱动表里，新树按抽取管位置接着用。
    pub(super) fn keep_tree_drives(&mut self, old: &[Option<(trees::TreeRun, TreeLink)>]) {
        for (run, link) in old.iter().flatten() {
            let (Some(head), Some(pump)) = (head_of(run), link.pump()) else {
                continue;
            };
            if let Some(s) = state_of(pump) {
                self.drive_state.insert(head, s);
            }
        }
    }

    /// 用一个驱动件：手摇柄抽一包，发条盒上满发条。树的根段抽取管贴着它才有效果。
    pub(super) fn actuate_trees(&mut self, part: BlockPos, kind: Part, now_ms: u64) -> bool {
        let mut set = self.trees.set.write().unwrap_or_else(|e| e.into_inner());
        let mut done = false;
        for (run, link) in self.trees.runs.iter().zip(set.items.iter_mut()) {
            let Some(head) = head_of(run) else { continue };
            if !drive::neighbours(head).contains(&part) {
                continue;
            }
            done |= match (kind, link.pump().map(|p| p.drive)) {
                (Part::HandCrank, Some(Drive::Hand)) => link.hand_pulse(now_ms),
                (Part::ClockworkBox, Some(Drive::Clockwork { .. })) => link.wind(now_ms),
                _ => false,
            };
        }
        done
    }

    /// 在跑的树里泵的状态，存档时并进驱动表。
    pub(super) fn tree_drive_rows(&self) -> Vec<(BlockPos, DriveState)> {
        let set = self.trees.set.read().unwrap_or_else(|e| e.into_inner());
        self.trees
            .runs
            .iter()
            .zip(set.items.iter())
            .filter_map(|(run, link)| Some((head_of(run)?, state_of(link.pump()?)?)))
            .collect()
    }

    /// 读档后把驱动表里的发条状态落到已在跑的树上。
    pub(super) fn load_tree_drives(&mut self) {
        let mut set = self.trees.set.write().unwrap_or_else(|e| e.into_inner());
        for (run, link) in self.trees.runs.iter().zip(set.items.iter_mut()) {
            let saved = head_of(run).and_then(|h| self.drive_state.get(&h));
            if let (Some(s), Some(pump)) = (saved, link.pump_mut()) {
                if let (CLOCKWORK, Drive::Clockwork { .. }) = (s.kind, pump.drive) {
                    pump.drive = Drive::Clockwork {
                        turns: s.turns.min(MAX_TURNS),
                    };
                    pump.set_next_ms(s.next_ms);
                }
            }
        }
    }
}
