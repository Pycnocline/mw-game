//! 部分或全部区块卸载时，判定已在运行的管线是否与当前已载入的方块矛盾。
//!
//! 只要至少有一处相关方块未载入，且所有已载入的格子、标签、箭头、邻格和端点
//! 都与原有拓扑一致，就保留原有管线继续运转。

use super::conduits::Conduits;
use super::nets::around;
use mw_logistics::net::Chain;
use mw_logistics::net_tree::{End as TEnd, Start, Tree};
use mw_logistics::tree_link::TreeLink;
use mw_world::{BlockAccess, BlockPos, ChunkPos, World};
use std::collections::{BTreeMap, BTreeSet};

/// 链的每一格和六个邻格都已载入；避免在只载入一半时把岔口、环路或多端点误当成直链。
pub(super) fn chain_loaded(world: &World, chain: &Chain) -> bool {
    let loaded = |p: BlockPos| world.block(p).is_some();
    chain
        .cells
        .iter()
        .all(|&c| loaded(c) && around(c).all(loaded))
}

/// 校验一条直链。返回 `Some(未载入区块)` 表示未见矛盾且至少有一处未载入；
/// 全部已载入或已出现矛盾都返回 `None`，交给常规重建处理。
pub(super) fn chain_intact(
    world: &World,
    conduits: &Conduits,
    chain: &Chain,
    is_endpoint: &dyn Fn(BlockPos) -> bool,
    is_blocked: &dyn Fn(BlockPos) -> bool,
) -> Option<BTreeSet<ChunkPos>> {
    let mut missing = BTreeSet::new();
    let len = chain.cells.len();
    for (i, &cell) in chain.cells.iter().enumerate() {
        if conduits.tags().tag_at(cell) != chain.tag {
            return None;
        }
        if let Some(block) = world.block(cell) {
            let tier = chain.tiers[i];
            let wide = chain.wide.get(i).copied().unwrap_or(false);
            if conduits.blocks().get(block) != Some((chain.family, tier))
                || conduits.blocks().variant(block).is_wide() != wide
                || is_blocked(cell)
            {
                return None;
            }
        } else {
            missing.insert(cell.chunk());
        }
        if let Some(to) = conduits.arrows().get(cell) {
            let expected = chain.cells.get(i + 1).copied().unwrap_or(chain.target);
            if to != expected {
                return None;
            }
        }
        let prev = (i > 0).then(|| chain.cells[i - 1]);
        let next = chain.cells.get(i + 1).copied();
        let is_start = i == 0;
        let is_end = i + 1 == len;
        for n in around(cell) {
            if Some(n) == prev || Some(n) == next {
                continue;
            }
            match world.block(n) {
                None => {
                    missing.insert(n.chunk());
                }
                Some(block) => {
                    if conduits
                        .blocks()
                        .get(block)
                        .is_some_and(|(f, _)| f == chain.family)
                        && conduits.tags().tag_at(n) == chain.tag
                    {
                        return None;
                    }
                    if (is_start && n == chain.source) || (is_end && n == chain.target) {
                        continue;
                    }
                    if (is_start || is_end) && is_endpoint(n) {
                        return None;
                    }
                }
            }
        }
    }
    for end in [chain.source, chain.target] {
        match world.block(end) {
            None => {
                missing.insert(end.chunk());
            }
            Some(_) if !is_endpoint(end) => return None,
            Some(_) => {}
        }
    }
    (!missing.is_empty()).then_some(missing)
}

/// 校验一棵分叉管网。语义与 [`chain_intact`] 一致。
pub(super) fn tree_intact(
    world: &World,
    conduits: &Conduits,
    tree: &Tree,
    is_endpoint: &dyn Fn(BlockPos) -> bool,
) -> Option<BTreeSet<ChunkPos>> {
    let mut missing = BTreeSet::new();
    let members: BTreeSet<BlockPos> = tree.cells.iter().copied().collect();
    let mut specs: BTreeMap<BlockPos, (u8, bool)> = BTreeMap::new();
    let mut leaf_end: BTreeMap<BlockPos, BlockPos> = BTreeMap::new();
    for seg in &tree.segments {
        for ((&p, &t), &w) in seg.cells.iter().zip(&seg.tiers).zip(&seg.wide) {
            specs.insert(p, (t, w));
        }
        if seg.from == Start::Root {
            if let Some(&first) = seg.cells.first() {
                leaf_end.insert(first, tree.source);
            }
        }
        if let TEnd::Target(target) = seg.to {
            if let Some(&last) = seg.cells.last() {
                leaf_end.insert(last, target);
            }
        }
    }
    for &(p, t, w) in &tree.forks {
        specs.insert(p, (t, w));
    }
    for (&cell, &(tier, wide)) in &specs {
        if conduits.tags().tag_at(cell) != tree.tag {
            return None;
        }
        if let Some(block) = world.block(cell) {
            if conduits.blocks().get(block) != Some((tree.family, tier))
                || conduits.blocks().variant(block).is_wide() != wide
            {
                return None;
            }
        } else {
            missing.insert(cell.chunk());
        }
        let expected_end = leaf_end.get(&cell).copied();
        for n in around(cell) {
            if members.contains(&n) {
                continue;
            }
            match world.block(n) {
                None => {
                    missing.insert(n.chunk());
                }
                Some(block) => {
                    if conduits
                        .blocks()
                        .get(block)
                        .is_some_and(|(f, _)| f == tree.family)
                        && conduits.tags().tag_at(n) == tree.tag
                    {
                        return None;
                    }
                    if let Some(end) = expected_end {
                        if n != end && is_endpoint(n) {
                            return None;
                        }
                    }
                }
            }
        }
    }
    for end in std::iter::once(tree.source).chain(TreeLink::target_cells(tree)) {
        match world.block(end) {
            None => {
                missing.insert(end.chunk());
            }
            Some(_) if !is_endpoint(end) => return None,
            Some(_) => {}
        }
    }
    (!missing.is_empty()).then_some(missing)
}
