//! Branching runs: a tree of pipe cells with forks (design: networks-from-blocks, step 6).
//!
//! [`scan_tree`] reads the same world and tags as [`crate::net::scan`], but accepts a run in which
//! some cells touch three or more pipe cells (forks). The run must still be a tree: no loops, and
//! every leaf cell touches exactly one endpoint block. One leaf endpoint is the source, every
//! other leaf endpoint is a target. A run without forks is a plain chain and is refused with
//! [`TreeError::NoForks`] so the caller keeps using [`crate::net::scan`].
//!
//! The result is pure data: segments between forks, in a fixed order. Moving cargo along it is
//! the runtime's job; this module never touches a store.

use crate::conduit::{ConduitBlocks, Family};
use crate::net::Ends;
use crate::tag::{Tag, TagMap};
use mw_world::{BlockAccess, BlockPos};
use std::collections::BTreeSet;

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// Why a run is not a branching tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeError {
    /// The seed is not a conduit.
    NotConduit,
    /// No cell forks: use the plain chain scan.
    NoForks,
    /// The cells contain a loop.
    Loop,
    /// This leaf cell touches no endpoint block.
    NoEndpoint(BlockPos),
    /// This leaf cell touches more than one endpoint block.
    Ambiguous(BlockPos),
    /// Fewer than two leaves, so there is no source and target.
    TooSmall,
}

/// Where a segment starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// At the root: the leaf cell next to the source endpoint is the first cell.
    Root,
    /// After this fork cell.
    Fork(BlockPos),
}

/// Where a segment ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// At a target endpoint block touching the last cell.
    Target(BlockPos),
    /// At this fork cell, which is not part of the segment.
    Fork(BlockPos),
}

/// A straight-through stretch of pipe cells between two nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub from: Start,
    pub to: End,
    /// Cells in flow order, forks excluded. Empty when two forks touch each other.
    pub cells: Vec<BlockPos>,
    /// Tier of each cell.
    pub tiers: Vec<u8>,
    /// Whether each cell is a wide pipe.
    pub wide: Vec<bool>,
}

/// A scanned branching run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub family: Family,
    pub tag: Tag,
    /// The source endpoint block.
    pub source: BlockPos,
    /// Every pipe cell, sorted.
    pub cells: Vec<BlockPos>,
    /// Fork cells, sorted, with the tier and width of the cell itself.
    pub forks: Vec<(BlockPos, u8, bool)>,
    /// Segments in depth-first order from the root, exits taken in neighbour-sorted order.
    pub segments: Vec<Segment>,
}

fn around(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    STEPS.iter().map(move |s| p.offset(*s))
}

/// Scan the branching run that contains the conduit cell `seed`.
pub fn scan_tree<W: BlockAccess>(
    world: &W,
    blocks: &ConduitBlocks,
    tags: &TagMap,
    ends: &dyn Ends,
    seed: BlockPos,
) -> Result<Tree, TreeError> {
    let kind = |p: BlockPos| world.block(p).and_then(|b| blocks.get(b));
    let (family, _) = kind(seed).ok_or(TreeError::NotConduit)?;
    let tag = tags.tag_at(seed);
    let same = |p: BlockPos| kind(p).is_some_and(|(f, _)| f == family) && tags.tag_at(p) == tag;
    let links = |p: BlockPos| {
        let mut v: Vec<BlockPos> = around(p).filter(|&n| same(n)).collect();
        v.sort_unstable_by_key(|n| (n.x, n.y, n.z));
        v
    };
    let mut seen = BTreeSet::from([seed]);
    let mut queue = vec![seed];
    let mut edges = 0usize;
    while let Some(c) = queue.pop() {
        for n in links(c) {
            edges += 1;
            if seen.insert(n) {
                queue.push(n);
            }
        }
    }
    let key = |p: &BlockPos| (p.x, p.y, p.z);
    let cells: Vec<BlockPos> = seen.iter().copied().collect();
    // `edges` counted each link from both sides.
    if edges / 2 + 1 != cells.len() {
        return Err(TreeError::Loop);
    }
    let forks: Vec<BlockPos> = cells
        .iter()
        .copied()
        .filter(|&c| links(c).len() >= 3)
        .collect();
    if forks.is_empty() {
        return Err(TreeError::NoForks);
    }
    let leaves: Vec<BlockPos> = cells
        .iter()
        .copied()
        .filter(|&c| links(c).len() == 1)
        .collect();
    if leaves.len() < 2 {
        return Err(TreeError::TooSmall);
    }
    let mut endpoint_of = Vec::new();
    for &leaf in &leaves {
        let touch: Vec<BlockPos> = around(leaf).filter(|&n| ends.is_endpoint(n)).collect();
        match touch.as_slice() {
            [] => return Err(TreeError::NoEndpoint(leaf)),
            [e] => endpoint_of.push((leaf, *e)),
            _ => return Err(TreeError::Ambiguous(leaf)),
        }
    }
    // Containers first, then the smaller coordinate: the same rule as a plain chain.
    let (root, source) = *endpoint_of
        .iter()
        .min_by_key(|(_, e)| (!ends.is_container(*e), key(e)))
        .expect("at least two leaves");
    let tier = |c: BlockPos| kind(c).map_or(0, |(_, t)| t);
    let is_wide = |c: BlockPos| world.block(c).is_some_and(|b| blocks.variant(b).is_wide());
    let mut segments = Vec::new();
    // Work items: the cell to enter, the cell before it, and where the segment starts.
    let mut stack = vec![(root, None::<BlockPos>, Start::Root)];
    while let Some((first, prev, from)) = stack.pop() {
        let mut path = Vec::new();
        let (mut at, mut before) = (first, prev);
        let end = loop {
            if forks.contains(&at) {
                break End::Fork(at);
            }
            path.push(at);
            let next: Vec<BlockPos> = links(at)
                .into_iter()
                .filter(|&n| Some(n) != before)
                .collect();
            match next.as_slice() {
                [] => {
                    let leaf = endpoint_of.iter().find(|(l, _)| *l == at);
                    break End::Target(leaf.expect("a dead end is a leaf").1);
                }
                [n] => {
                    before = Some(at);
                    at = *n;
                }
                _ => unreachable!("only a fork has more than one way on"),
            }
        };
        if let End::Fork(f) = end {
            // Leave the fork on every side except the one the segment came from.
            let came = path.last().copied().or(match from {
                Start::Fork(p) => Some(p),
                Start::Root => None,
            });
            let mut exits: Vec<BlockPos> =
                links(f).into_iter().filter(|&n| Some(n) != came).collect();
            exits.reverse(); // the smallest is popped first
            stack.extend(exits.into_iter().map(|n| (n, Some(f), Start::Fork(f))));
        }
        segments.push(Segment {
            from,
            to: end,
            tiers: path.iter().map(|&c| tier(c)).collect(),
            wide: path.iter().map(|&c| is_wide(c)).collect(),
            cells: path,
        });
    }
    Ok(Tree {
        family,
        tag,
        source,
        cells,
        forks: forks.iter().map(|&f| (f, tier(f), is_wide(f))).collect(),
        segments,
    })
}
