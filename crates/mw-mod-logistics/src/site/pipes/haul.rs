//! 物品管搬家，约定见 `moves.rs`。

use super::trees::{key_of, TreeRun};
use super::*;
use crate::site::moves::Moves;
use mw_logistics::tree_link::TreeLink;

/// 一条线和它的运行状态。
type Lines<R, L> = Vec<(R, L)>;

/// 把要跟着搬的线挑到前面那张表，两张表里的次序不变。
fn split<R, L>(
    runs: Vec<R>,
    links: Vec<L>,
    goes: impl Fn(&R) -> bool,
) -> (Lines<R, L>, Lines<R, L>) {
    let lines = runs.into_iter().zip(links);
    lines.partition(|(run, _)| goes(run))
}

impl Pipes {
    /// 管子和两端搬到新位置。断开的线里的货在下一次重建时一并交还。
    ///
    /// 调用前要先让管线看过此前的方块变化；新位置的方块变化在这之后再交进来。
    /// 传输节点和调度网的设置不跟着走。
    /// 返回转过方向后会反着流的线，交给 [`Conduits::keep_ways`]。
    pub fn haul(&mut self, moves: &Moves) -> Vec<Chain> {
        let flipped = self.haul_runs(moves);
        self.haul_trees(moves);
        moves.repark(&mut self.parked);
        moves.rekey(&mut self.filters);
        moves.rekey(&mut self.limits);
        moves.rekey(&mut self.drive_state);
        let mut cells = Vec::new();
        for (from, to) in moves.pairs() {
            for (slots, whole) in [(0..=MAX_EXITS, false), (ENTRY_SLOT..=ENTRY_SLOT, true)] {
                for slot in slots {
                    let list = self.lists.remove(&(from, slot));
                    let rule = self.rules.remove(&(from, slot));
                    if list.is_some() || rule.is_some() {
                        cells.push((from, to, slot, whole, list, rule));
                    }
                }
            }
        }
        for (from, to, slot, whole, list, rule) in cells {
            let turned = self.exit_moves.get(&(from, slot)).copied();
            let slot = turned.filter(|_| !whole).unwrap_or(slot);
            self.lists.extend(list.map(|l| ((to, slot), l)));
            self.rules.extend(rule.map(|r| ((to, slot), r)));
        }
        self.exit_moves.clear();
        flipped
    }

    fn haul_runs(&mut self, moves: &Moves) -> Vec<Chain> {
        let shared = self.links.clone();
        let mut set = shared.write().unwrap_or_else(|e| e.into_inner());
        let goes = |r: &Run| {
            let mut all = r
                .chain
                .cells
                .iter()
                .chain([&r.chain.source, &r.chain.target]);
            all.any(|&p| moves.at(p).is_some())
        };
        if !self.runs.iter().any(goes) {
            return Vec::new();
        }
        let (items, _) = set.replace(Vec::new(), Vec::new());
        let slots = self.motors.slots.clone();
        let mut slots = slots.write().unwrap_or_else(|e| e.into_inner());
        if !slots.is_empty() {
            let mut stay = self.runs.iter().map(|r| !goes(r));
            slots.retain(|_| stay.next().unwrap_or(true));
        }
        let (gone, kept) = split(std::mem::take(&mut self.runs), items, goes);
        let mut flipped = Vec::new();
        for (run, link) in gone {
            self.drive_state.extend(drive::drive_row(&run, &link));
            let alike = matches!(
                run.ends,
                (End::Machine(_), End::Machine(_)) | (End::Chest(..), End::Chest(..))
            );
            flipped.extend(moves.flipped(&run.chain, alike));
            let left = moves.park(&mut self.parked, &run.chain, link.line.capture());
            if let Some(state) = left.filter(|s| s.count() > 0) {
                let at = moves.at(run.chain.source).unwrap_or(run.chain.source);
                self.cut.push(state.release(at));
            }
        }
        let (runs, items) = kept.into_iter().unzip();
        self.runs = runs;
        set.replace(items, Vec::new());
        self.dirty = true;
        flipped
    }

    fn haul_trees(&mut self, moves: &Moves) {
        let shared = self.trees.set.clone();
        let mut set = shared.write().unwrap_or_else(|e| e.into_inner());
        let goes = |r: &TreeRun| {
            let targets = TreeLink::target_cells(&r.tree);
            let mut all = r.tree.cells.iter().chain(&targets).chain([&r.tree.source]);
            all.any(|&p| moves.at(p).is_some())
        };
        if !self.trees.runs.iter().any(goes) {
            return;
        }
        let slots = self.motors.tree_slots.clone();
        let mut slots = slots.write().unwrap_or_else(|e| e.into_inner());
        if !slots.is_empty() {
            let mut stay = self.trees.runs.iter().map(|r| !goes(r));
            slots.retain(|_| stay.next().unwrap_or(true));
        }
        let links = set.replace(Vec::new());
        let (gone, kept) = split(std::mem::take(&mut self.trees.runs), links, goes);
        for (run, link) in gone {
            self.drive_state
                .extend(super::tree_settings::drive_row(&run, &link));
            let state = link.capture();
            let Some(new) = run.tree.relaid(|p| moves.at(p)) else {
                let at = moves.at(run.tree.source).unwrap_or(run.tree.source);
                let lost = super::trees_codec::dropped(at, &state);
                self.cut.extend((!lost.items.is_empty()).then_some(lost));
                continue;
            };
            for &(fork, _, _) in &run.tree.forks {
                for exit in 0..MAX_EXITS {
                    let to = moves.at(fork).and_then(|f| new.exit(f, exit));
                    self.exit_moves.extend(to.map(|to| ((fork, exit), to)));
                }
            }
            self.trees
                .parked
                .insert(key_of(&new.tree), new.state(&state));
        }
        let (runs, links) = kept.into_iter().unzip();
        self.trees.runs = runs;
        set.replace(links);
        self.dirty = true;
    }

    /// 搬家时要带上的位置：管格、驱动件，和在跑的线的两端。
    pub fn haul_spots(&self) -> BTreeSet<BlockPos> {
        let mut out = self.cells.clone();
        out.extend(self.parts.keys());
        for r in &self.runs {
            out.extend([r.chain.source, r.chain.target]);
        }
        for r in &self.trees.runs {
            out.insert(r.tree.source);
            out.extend(TreeLink::target_cells(&r.tree));
        }
        out
    }
}
