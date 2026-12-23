//! 电缆部分的留存。改动过的格子和它们的负向邻格重新找链路，其余链路只平移编号，
//! 结果与从头建一遍逐项相同。
use super::{cable_link, CableIndex, AHEAD};
use crate::cables::{CableKind, CableMap};
use mw_power::Link;
use mw_world::{BlockPos, Face};
use std::collections::BTreeMap;
use std::ops::Range;

/// 上次接线时的电缆与链路。只在没有拉开的开关时留存。
#[derive(Clone, Default)]
pub(in crate::cables) struct Kept {
    pub(super) index: CableIndex,
    pub(super) links: Vec<Link>,
}

/// 上次留存之后动过的电缆格。动得太多时不再逐格记，下次从头建。
#[derive(Default)]
pub(in crate::cables) struct Touched {
    cells: Vec<BlockPos>,
    many: bool,
}

impl Touched {
    pub(in crate::cables) fn note(&mut self, pos: BlockPos, cables: usize) {
        if self.many {
            return;
        }
        self.cells.push(pos);
        if self.cells.len() > 16 + cables / 64 {
            self.many = true;
            self.cells = Vec::new();
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.cells.is_empty() && !self.many
    }
}

impl CableMap {
    /// 让留存的电缆部分跟上改动，供随后的建网直接取用。
    pub(in crate::cables) fn refresh_skeleton(&mut self) {
        let mut touched = std::mem::take(&mut self.wires.touched);
        if self.switches.any_open() {
            // 拉开的开关会断开链路，留存里没有这一层。
            self.kept = None;
            return;
        }
        let fresh = match &self.kept {
            Some(_) if touched.is_empty() => return,
            Some(kept) if !touched.many => {
                touched.cells.sort_unstable();
                touched.cells.dedup();
                kept.splice(&touched.cells, &self.wires.at)
            }
            _ => {
                let index = self.cable_index();
                let links = self.cable_links(&index);
                Kept { index, links }
            }
        };
        self.kept = Some(fresh);
    }
}

impl Kept {
    /// `touched` 升序且不重复，`at` 是改动之后的电缆。
    fn splice(&self, touched: &[BlockPos], at: &BTreeMap<BlockPos, CableKind>) -> Self {
        let old = &self.index.0;
        let mut cells = Vec::with_capacity(at.len());
        // 旧编号到新编号，拆掉的格子没有新编号。
        let mut moved = Vec::with_capacity(old.len());
        let mut from = 0;
        let copy = |cells: &mut Vec<BlockPos>, moved: &mut Vec<usize>, run: Range<usize>| {
            moved.extend(cells.len()..cells.len() + run.len());
            cells.extend_from_slice(&old[run]);
        };
        for pos in touched {
            let i = old.partition_point(|p| p < pos);
            copy(&mut cells, &mut moved, from..i);
            from = i;
            let stays = at.contains_key(pos);
            if old.get(i) == Some(pos) {
                moved.push(if stays { cells.len() } else { usize::MAX });
                from = i + 1;
            }
            if stays {
                cells.push(*pos);
            }
        }
        copy(&mut cells, &mut moved, from..old.len());
        let index = CableIndex(cells);

        let behind = [Face::NegX, Face::NegY, Face::NegZ];
        let mut redo: Vec<usize> = touched
            .iter()
            .flat_map(|&p| behind.map(|f| p.neighbor(f)).into_iter().chain([p]))
            .filter_map(|p| index.get(p))
            .collect();
        redo.sort_unstable();
        redo.dedup();

        let mut links = Vec::with_capacity(self.links.len() + 3 * redo.len());
        let search = |a: usize, links: &mut Vec<Link>| {
            let pos = index.0[a];
            for next in AHEAD.map(|f| pos.neighbor(f)) {
                if let Some(b) = index.get(next) {
                    links.push(cable_link((a, &at[&pos]), (b, &at[&next])));
                }
            }
        };
        let mut redo = redo.into_iter().peekable();
        let mut redone = None;
        for link in &self.links {
            let a = moved[link.a];
            if a == usize::MAX {
                continue;
            }
            while let Some(n) = redo.next_if(|&n| n <= a) {
                search(n, &mut links);
                redone = Some(n);
            }
            if redone != Some(a) {
                let b = moved[link.b];
                links.push(Link { a, b, ..*link });
            }
        }
        redo.for_each(|n| search(n, &mut links));
        Self { index, links }
    }
}
