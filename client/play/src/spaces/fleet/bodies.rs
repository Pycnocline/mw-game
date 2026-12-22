//! 载具上占好几格的整机：挖一格就整台拆，撞坏了不留看不见的占位格。
use crate::game::VoxelGame;
use mw_fleet::Lost;
use mw_space_store::SpaceKey;
use mw_world::body::{cells_of, home_of};
use mw_world::{BlockPos, BlockRegistry, Body, AIR};
use std::collections::BTreeSet;

impl VoxelGame {
    /// `at` 属于一台整机时先拆掉占位格，返回主格；其余方块原样返回。
    pub(in crate::spaces) fn strip_body(&mut self, key: SpaceKey, at: BlockPos) -> BlockPos {
        let registry = self.registry.clone();
        let Some(space) = self.dim.spaces.spaces.get(key) else {
            return at;
        };
        let Some((home, block)) = home_of(space, &*registry, at) else {
            return at;
        };
        let fills = cells_of(&*registry, home, block);
        let mine: Vec<_> = fills
            .filter(|p| home_of(space, &*registry, *p).is_some_and(|h| h.0 == home))
            .collect();
        for cell in mine {
            self.clear_cell(key, cell);
        }
        home
    }

    /// 撞坏以后，主格已经不在的占位格一并去掉。
    pub(super) fn tidy_bodies(&mut self, lost: &[Lost], split: &[(SpaceKey, SpaceKey)]) {
        let registry = self.registry.clone();
        let parts = |b| registry.body(b).is_some();
        if split.is_empty() && !lost.iter().any(|l| parts(l.block)) {
            return;
        }
        let keys: BTreeSet<_> = lost.iter().map(|l| l.from.0).collect();
        let keys: BTreeSet<_> = keys
            .into_iter()
            .chain(split.iter().flat_map(|(old, new)| [*old, *new]))
            .collect();
        for key in keys {
            let Some(space) = self.dim.spaces.spaces.get(key) else {
                continue;
            };
            let orphan = |p: BlockPos, b| {
                matches!(registry.body(b), Some(Body::Fill(_)))
                    && home_of(space, &*registry, p).is_none()
            };
            let cells = space.cells().into_iter();
            let orphans: Vec<_> = cells.filter(|(p, b)| orphan(*p, *b)).collect();
            for (at, _) in orphans {
                self.clear_cell(key, at);
            }
        }
    }

    /// 去掉一格，不掉东西。
    fn clear_cell(&mut self, key: SpaceKey, at: BlockPos) {
        let old = self
            .dim
            .spaces
            .spaces
            .get_mut(key)
            .and_then(|s| s.set(at, AIR));
        if let Some(old) = old.filter(|b| *b != AIR) {
            self.reweigh(key, at, old, None);
        }
    }
}
