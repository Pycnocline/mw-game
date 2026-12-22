//! 分叉管网上的过滤管、限量管和抽取管：重建后把设置落到树的各段。
//!
//! - 过滤：根段的过滤管管入口，取根段里最先扫到的有名单的格子。分支段（出口段）里的过滤管当成该出口的
//!   分拣条件：和分拣管名单取交集，只设过滤管就以它为名单；交集为空时出口关闭。不能让出口线自己拒收，
//!   那会卡住岔口，所以做在岔口选出口这一步。
//! - 限量：段里的限量管给这一段的线设上限（多个取最小）。出口段的上限连目标里已有的数量一起算，
//!   某个物品到顶的出口对岔口来说是忙的，货改走别的出口，没有出口收时留在岔口里。
//!   根段的限量只数根段自己的在途货（根段的另一头是岔口），带不带抽取管都生效。
//! - 抽取：根段第一格是抽取管时，根线不再自己取货，改由旁边的手摇柄、发条盒或小型动力机驱动；
//!   泵的名单跟着根段过滤。发条状态与直链共用 `pipes_drives` 域，键是抽取管的位置。

use super::drive::{state_of, DriveState, CLOCKWORK};
use super::*;
use mw_logistics::conduit::Part;
use mw_logistics::junction::{listed, NOTHING};
use mw_logistics::net_tree::{Start, Tree};
use mw_logistics::pump::{Drive, MAX_TURNS};
use mw_logistics::tree_link::TreeLink;

/// 一棵树的抽取管位置和泵的状态，没有可存状态的泵返回 `None`。
pub(super) fn drive_row(run: &trees::TreeRun, link: &TreeLink) -> Option<(BlockPos, DriveState)> {
    Some((head_of(run)?, state_of(link.pump()?)?))
}

pub(super) fn head_of(run: &trees::TreeRun) -> Option<BlockPos> {
    run.tree
        .segments
        .iter()
        .find(|s| s.from == Start::Root)?
        .cells
        .first()
        .copied()
}

/// 一个出口的有效名单：分拣管名单和出口段里过滤管名单取交集；两边都没有就不限（空）。
/// 交集为空时返回只含 [`NOTHING`] 的名单，出口关闭。
pub(super) fn exit_list(
    tree: &Tree,
    lists: &BTreeMap<(BlockPos, u8), Vec<u32>>,
    filters: &BTreeMap<BlockPos, Vec<u32>>,
    fork: BlockPos,
    exit: usize,
) -> Vec<u32> {
    let sorter = lists.get(&(fork, exit as u8)).filter(|l| !l.is_empty());
    let filter = tree
        .segments
        .iter()
        .filter(|s| s.from == Start::Fork(fork))
        .nth(exit)
        .and_then(|s| s.cells.iter().find_map(|c| filters.get(c)))
        .filter(|l| !l.is_empty());
    match (sorter, filter) {
        (None, None) => Vec::new(),
        (Some(l), None) | (None, Some(l)) => l.clone(),
        (Some(a), Some(b)) => {
            let both: Vec<u32> = a.iter().copied().filter(|&i| listed(b, i)).collect();
            if both.is_empty() {
                vec![NOTHING]
            } else {
                both
            }
        }
    }
}

impl Pipes {
    /// 重建后把过滤、限量和泵落到每棵树上。
    pub(super) fn apply_tree_settings(&mut self, factory: &Factory) {
        let now = factory.plant.now_ms();
        let motors = !self.motors.want.is_empty();
        let mut slots = Vec::new();
        let mut set = self.trees.set.write().unwrap_or_else(|e| e.into_inner());
        for (run, link) in self.trees.runs.iter().zip(set.items.iter_mut()) {
            // 动力机口的序号会随别的口增减而变，有动力机时每次都全部重查。
            if !run.fresh && !motors {
                slots.push(None);
                continue;
            }
            let root = run.tree.segments.iter().position(|s| s.from == Start::Root);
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
        self.trees.runs.iter_mut().for_each(|r| r.fresh = false);
        *self
            .motors
            .tree_slots
            .write()
            .unwrap_or_else(|e| e.into_inner()) = slots;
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
            .filter_map(|(run, link)| drive_row(run, link))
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
