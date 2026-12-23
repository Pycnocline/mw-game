//! 流体管搬家，约定见 `moves.rs`。

use super::*;
use crate::site::moves::Moves;

impl FluidPipes {
    /// 管子和两端搬到新位置，同 [`crate::site::Pipes::haul`]。
    pub fn haul(&mut self, moves: &Moves) -> Vec<Chain> {
        moves.repark(&mut self.parked);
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
        let mut set = self.links.write().unwrap_or_else(|e| e.into_inner());
        let (_, links) = set.replace(Vec::new(), Vec::new());
        let runs = std::mem::take(&mut self.runs).into_iter().zip(links);
        let (gone, kept): (Vec<_>, Vec<_>) = runs.partition(|(r, _)| goes(r));
        let mut flipped = Vec::new();
        for (run, link) in gone {
            let alike = matches!(
                run.ends,
                (End::Machine(_), End::Machine(_)) | (End::Tank(..), End::Tank(..))
            );
            flipped.extend(moves.flipped(&run.chain, alike));
            let left = moves.park(&mut self.parked, &run.chain, link.line.capture());
            if let Some(state) = left.filter(|s| s.count() > 0) {
                let at = moves.at(run.chain.source).unwrap_or(run.chain.source);
                self.cut.push(state.release(at));
            }
        }
        let (runs, links) = kept.into_iter().unzip();
        self.runs = runs;
        set.replace(Vec::new(), links);
        self.dirty = true;
        flipped
    }

    /// 搬家时要带上的位置：管格和在跑的线的两端。
    pub fn haul_spots(&self) -> BTreeSet<BlockPos> {
        let ends = self.runs.iter();
        let ends = ends.flat_map(|r| [r.chain.source, r.chain.target]);
        self.cells.iter().copied().chain(ends).collect()
    }
}
