//! 管线搬家：方块换到别的位置时，管里的货、标签、箭头和设置跟过去。
//!
//! 整条线（管子和两端）一起搬的，货停放到新路线上，等那里的方块交给工厂时原样接着走；
//! 只搬走一部分的，线断开，货交还调用方，不会消失。

use super::conduits::Conduits;
use super::transit::{Parked, Route};
use mw_logistics::net::Chain;
use mw_world::{delta3, BlockPos};
use std::collections::BTreeMap;

/// 一批方块从哪里搬到哪里，一起转过几个直角（每个直角把 +x 转到 -z）。
#[derive(Clone, Debug, Default)]
pub struct Moves {
    to: BTreeMap<BlockPos, BlockPos>,
    turn: u8,
}

impl Moves {
    /// 记下每一格的去处。
    pub fn new(moves: impl IntoIterator<Item = (BlockPos, BlockPos)>, turn: u8) -> Self {
        Self {
            to: moves.into_iter().collect(),
            turn: turn % 4,
        }
    }

    /// 这一格搬去哪里；不搬时为 `None`。
    pub fn at(&self, from: BlockPos) -> Option<BlockPos> {
        self.to.get(&from).copied()
    }

    /// 从 `cell` 指向邻格 `next` 的方向，搬过去以后指着谁。
    fn toward(&self, cell: BlockPos, next: BlockPos) -> Option<BlockPos> {
        let way = delta3([next.x, next.y, next.z], [cell.x, cell.y, cell.z]);
        let way = (0..self.turn).fold(way, |[x, y, z], _| [z, y, -x]);
        Some(self.at(cell)?.offset(way))
    }

    /// 换掉按格子记的表里的键。
    pub(super) fn rekey<V>(&self, map: &mut BTreeMap<BlockPos, V>) {
        let gone = |(from, to)| Some((to, map.remove(&from)?));
        let moved: Vec<_> = self.pairs().filter_map(gone).collect();
        map.extend(moved);
    }

    pub(super) fn pairs(&self) -> impl Iterator<Item = (BlockPos, BlockPos)> + '_ {
        self.to.iter().map(|(&a, &b)| (a, b))
    }

    /// 整条直链一起搬时的新链。
    pub(super) fn chain(&self, old: &Chain) -> Option<Chain> {
        Some(Chain {
            cells: old
                .cells
                .iter()
                .map(|&c| self.at(c))
                .collect::<Option<_>>()?,
            source: self.at(old.source)?,
            target: self.at(old.target)?,
            ..old.clone()
        })
    }

    /// 两端同类的线没有箭头时，从坐标小的一端流向大的；转过方向以后会反着流的，返回它的新链。
    pub(super) fn flipped(&self, old: &Chain, alike: bool) -> Option<Chain> {
        let new = self.chain(old).filter(|_| alike && self.turn != 0)?;
        let key = |p: BlockPos| (p.x, p.y, p.z);
        (key(new.source) > key(new.target)).then_some(new)
    }

    /// 停放着还没接上的货也跟着换路线；只搬走一部分的留在原处，等着按失效的旧线退还。
    pub(super) fn repark<S>(&self, parked: &mut Parked<S>) {
        for (route, state) in std::mem::take(parked) {
            let route = route.moved(|p| self.at(p)).unwrap_or(route);
            parked.insert(route, state);
        }
    }

    /// 刚停下的一条线：整条跟着搬的停放到新路线，否则把状态还回来。
    pub(super) fn park<S>(&self, parked: &mut Parked<S>, chain: &Chain, state: S) -> Option<S> {
        match self.chain(chain) {
            Some(new) => {
                parked.insert(Route::of(&new), state);
                None
            }
            None => Some(state),
        }
    }
}

impl Conduits {
    /// 管子搬家，标签和流向箭头跟着走。
    pub fn haul(&mut self, moves: &Moves) {
        let (tags, _, arrows) = self.tables_mut();
        let mut kept = Vec::new();
        for (from, to) in moves.pairs() {
            let arrow = arrows.get(from).and_then(|next| moves.toward(from, next));
            let tag = tags.tag_at(from);
            if arrow.is_some() || tag != 0 {
                kept.push((to, tag, arrow));
            }
            tags.remove(from);
            arrows.clear(from);
        }
        for (to, tag, arrow) in kept {
            tags.set(to, tag);
            if let Some(next) = arrow {
                arrows.set(to, next);
            }
        }
    }

    /// 转过方向以后会反着流的线，补一个箭头让它照原样流；已经有箭头的不动。
    pub fn keep_ways(&mut self, flipped: Vec<Chain>) {
        let (_, _, arrows) = self.tables_mut();
        for chain in flipped {
            let set = chain.cells.iter().any(|c| arrows.get(*c).is_some());
            if let Some(&last) = chain.cells.last().filter(|_| !set) {
                arrows.set(last, chain.target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_turn_with_the_cells() {
        let at = |x, z| BlockPos::new(x, 5, z);
        let m = Moves::new([(at(0, 0), at(90, 9)), (at(1, 0), at(90, 8))], 5);
        assert_eq!(m.toward(at(0, 0), at(1, 0)), Some(at(90, 8)));
        assert_eq!(m.toward(at(0, 0), at(0, 1)), Some(at(91, 9)));
        let up = |p: BlockPos| p.offset([0, 1, 0]);
        assert_eq!(m.toward(at(0, 0), up(at(0, 0))), Some(up(at(90, 9))));
        assert_eq!(m.toward(at(4, 4), at(4, 5)), None);
        let mut map = BTreeMap::from([(at(0, 0), 'a'), (at(7, 7), 'b')]);
        m.rekey(&mut map);
        assert_eq!(map, BTreeMap::from([(at(90, 9), 'a'), (at(7, 7), 'b')]));
    }
}
