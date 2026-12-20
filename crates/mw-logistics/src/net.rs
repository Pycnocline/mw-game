//! Scan a straight pipe run out of the world.
//!
//! A run is a chain of conduit cells of one family and one tag where every
//! cell touches at most two others, and each end cell touches exactly one
//! endpoint block (a machine, chest or tank). This module only reads the world
//! and the tag map. It knows nothing about machines or the factory clock.
//! Branches, loops and ends that touch no endpoint or several are refused with
//! a reason, and nothing about them changes.

use crate::conduit::{ConduitBlocks, Family};
use crate::tag::{Tag, TagMap};
use mw_world::{BlockAccess, BlockId, BlockPos};
use std::collections::{BTreeSet, VecDeque};

/// A runnable pipe run, ordered from the source end to the target end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub family: Family,
    pub tag: Tag,
    /// Conduit cells from the source side to the target side.
    pub cells: Vec<BlockPos>,
    /// Tier of each cell, same order as `cells`.
    pub tiers: Vec<u8>,
    /// Whether each cell is a wide pipe, same order as `cells`.
    pub wide: Vec<bool>,
    /// Endpoint block the run draws from.
    pub source: BlockPos,
    /// Endpoint block the run delivers to.
    pub target: BlockPos,
}

/// Why a run is not started. Cargo already in it is never touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skipped {
    /// The seed is not a conduit.
    NotConduit,
    /// This cell touches more than two cells of the run.
    Branch(BlockPos),
    /// Every cell touches two others: there is no end.
    Loop,
    /// This end cell touches no endpoint block.
    NoEndpoint(BlockPos),
    /// This end cell touches more than one endpoint block.
    Ambiguous(BlockPos),
    /// Both ends reach the same endpoint block.
    SameEndpoint(BlockPos),
    /// Two arrows in the run point against each other, or one points off it.
    ArrowConflict(BlockPos),
}

/// Decides which end is the source. Replaceable once pumps or valves give a
/// run an explicit direction.
pub trait Direction {
    /// True when `a` should be the source and `b` the target.
    fn source_is_first(
        &self,
        a: BlockPos,
        b: BlockPos,
        a_container: bool,
        b_container: bool,
    ) -> bool;

    /// The neighbouring cell this conduit cell is set to flow toward, if the
    /// player gave it an arrow. Arrows win over [`Direction::source_is_first`].
    fn arrow(&self, _cell: BlockPos) -> Option<BlockPos> {
        None
    }
}

/// A container end is the source of a run to a non-container. Otherwise the
/// smaller coordinate (x, then y, then z) is the source.
#[derive(Default)]
pub struct ContainerFirst;

impl Direction for ContainerFirst {
    fn source_is_first(&self, a: BlockPos, b: BlockPos, ac: bool, bc: bool) -> bool {
        match (ac, bc) {
            (true, false) => true,
            (false, true) => false,
            _ => (a.x, a.y, a.z) <= (b.x, b.y, b.z),
        }
    }
}

/// Which cells are endpoint blocks (machines, chests, tanks) and which of
/// those are containers. The caller answers from whatever it knows: block
/// kinds, or the machines the factory holds.
pub trait Ends {
    fn is_endpoint(&self, p: BlockPos) -> bool;
    /// Containers are the source of a run to a non-container.
    fn is_container(&self, _p: BlockPos) -> bool {
        false
    }
}

/// [`Ends`] by block kind: every block of a listed kind is an endpoint.
pub struct BlockKinds<'a, W: BlockAccess> {
    pub world: &'a W,
    pub endpoints: &'a [BlockId],
    /// The subset that counts as a container for direction.
    pub containers: &'a [BlockId],
}

impl<W: BlockAccess> Ends for BlockKinds<'_, W> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.world
            .block(p)
            .is_some_and(|b| self.endpoints.contains(&b))
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.world
            .block(p)
            .is_some_and(|b| self.containers.contains(&b))
    }
}

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

fn around(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    STEPS.iter().map(move |s| p.offset(*s))
}

/// Scan the run that contains the conduit cell `seed`.
pub fn scan<W: BlockAccess>(
    world: &W,
    blocks: &ConduitBlocks,
    tags: &TagMap,
    ends: &dyn Ends,
    dir: &dyn Direction,
    seed: BlockPos,
) -> Result<Chain, Skipped> {
    let kind = |p: BlockPos| world.block(p).and_then(|b| blocks.get(b));
    let (family, _) = kind(seed).ok_or(Skipped::NotConduit)?;
    let tag = tags.tag_at(seed);
    let same = |p: BlockPos| kind(p).is_some_and(|(f, _)| f == family) && tags.tag_at(p) == tag;
    let links = |p: BlockPos| around(p).filter(|&n| same(n)).collect::<Vec<_>>();

    let mut seen = BTreeSet::from([seed]);
    let mut queue = VecDeque::from([seed]);
    while let Some(c) = queue.pop_front() {
        let l = links(c);
        if l.len() > 2 {
            return Err(Skipped::Branch(c));
        }
        for n in l {
            if seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    let end_cells: Vec<BlockPos> = seen
        .iter()
        .copied()
        .filter(|&c| links(c).len() < 2)
        .collect();
    if end_cells.is_empty() {
        return Err(Skipped::Loop);
    }
    // A single cell is both ends. A longer run has exactly two end cells.
    let (a, b) = (end_cells[0], *end_cells.last().expect("not empty"));
    let touch = |c: BlockPos| {
        around(c)
            .filter(|&n| ends.is_endpoint(n))
            .collect::<Vec<_>>()
    };
    let (ea, eb) = if a == b {
        // A single cell: it needs one endpoint on each of two sides.
        let t = touch(a);
        match t.len() {
            0 | 1 => return Err(Skipped::NoEndpoint(a)),
            2 => (t[0], t[1]),
            _ => return Err(Skipped::Ambiguous(a)),
        }
    } else {
        let one = |c: BlockPos| match touch(c).as_slice() {
            [] => Err(Skipped::NoEndpoint(c)),
            [e] => Ok(*e),
            _ => Err(Skipped::Ambiguous(c)),
        };
        (one(a)?, one(b)?)
    };
    if ea == eb {
        return Err(Skipped::SameEndpoint(ea));
    }
    let walk = |first: BlockPos| {
        let mut cells = vec![first];
        let mut prev = None;
        // The run is a simple path (every cell has at most two links and it has an
        // end), so skipping the previous cell is enough; no membership scan needed.
        while let Some(next) = links(*cells.last().expect("not empty"))
            .into_iter()
            .find(|&n| Some(n) != prev)
        {
            prev = cells.last().copied();
            cells.push(next);
        }
        cells
    };
    let mut cells = walk(a);
    // Arrows decide the direction; without any, the direction rule does.
    let mut forward = None;
    for (i, &c) in cells.iter().enumerate() {
        let Some(to) = dir.arrow(c) else { continue };
        let says = if cells.get(i + 1) == Some(&to) {
            true
        } else if i > 0 && cells[i - 1] == to {
            false
        } else if to == eb && i + 1 == cells.len() {
            true
        } else if to == ea && i == 0 {
            false
        } else {
            return Err(Skipped::ArrowConflict(c));
        };
        if forward.is_some_and(|f| f != says) {
            return Err(Skipped::ArrowConflict(c));
        }
        forward = Some(says);
    }
    let forward = forward.unwrap_or_else(|| {
        dir.source_is_first(ea, eb, ends.is_container(ea), ends.is_container(eb))
    });
    let (source, target) = if forward { (ea, eb) } else { (eb, ea) };
    if !forward {
        cells.reverse();
    }
    let tiers = cells
        .iter()
        .map(|&c| kind(c).map_or(0, |(_, t)| t))
        .collect();
    let wide = cells
        .iter()
        .map(|&c| world.block(c).is_some_and(|b| blocks.variant(b).is_wide()))
        .collect();
    Ok(Chain {
        family,
        tag,
        cells,
        tiers,
        wide,
        source,
        target,
    })
}
