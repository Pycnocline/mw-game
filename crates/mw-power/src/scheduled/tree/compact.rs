//! The wiring tree with plain cable runs folded away. A run has no branch and no
//! terminal, so every cable on it always carries the same flow. One edge with
//! the tightest capacity stands for it, and remembers which cable to blame.

use super::NONE;
use crate::Power;

/// Flows and capacities are signed 64-bit. Totals up to this fit without overflow,
/// and a capacity clamped to twice as much can never be what limits a draw.
pub(super) const MAX_TOTAL: Power = 1 << 60;

/// Nodes in depth-first order, so each subtree is the interval up to `end`.
#[derive(Clone, Copy)]
pub(super) struct Branch {
    pub(super) capacity: i64,
    pub(super) parent: u32,
    pub(super) root: u32,
    pub(super) end: u32,
    /// The tightest cable of the run nearest to this node, and nearest to the
    /// parent. A search from a load blames the cable it reaches first.
    pub(super) low_edge: u32,
    pub(super) high_edge: u32,
}

/// One node of the full tree, in depth-first order.
#[derive(Clone, Copy)]
pub(super) struct Wire {
    pub(super) parent: u32,
    pub(super) end: u32,
    pub(super) edge: u32,
    pub(super) children: u32,
    pub(super) capacity: Power,
}

#[derive(Default)]
pub(super) struct Compact {
    /// Full depth-first number to folded number, [`NONE`] inside a run.
    pub(super) index: Vec<u32>,
    pub(super) branches: Vec<Branch>,
    /// First node of each component.
    pub(super) roots: Vec<u32>,
    /// The folded edge each link belongs to. [`NONE`] for links out of service.
    pub(super) owner: Vec<u32>,
}

impl Compact {
    /// Fold every node with one child that is not in `pinned`.
    pub(super) fn new(wires: &[Wire], pinned: &[bool], links: usize) -> Self {
        let mut index = vec![NONE; wires.len()];
        // Folded numbers before each full number, to translate interval ends.
        let mut before = Vec::with_capacity(wires.len() + 1);
        let mut kept = 0;
        for (at, wire) in wires.iter().enumerate() {
            before.push(kept);
            if pinned[at] || wire.children != 1 || wire.parent == NONE {
                index[at] = kept;
                kept += 1;
            }
        }
        before.push(kept);
        let mut branches: Vec<Branch> = Vec::with_capacity(kept as usize);
        let mut roots = Vec::new();
        let mut owner = vec![NONE; links];
        for (at, wire) in wires.iter().enumerate() {
            let id = index[at];
            if id == NONE {
                continue;
            }
            if wire.parent == NONE {
                roots.push(id);
            }
            let mut b = Branch {
                capacity: 0,
                parent: NONE,
                root: roots.len() as u32 - 1,
                end: before[wire.end as usize],
                low_edge: NONE,
                high_edge: NONE,
            };
            let mut tightest = Power::MAX;
            let mut up = *wire;
            while up.parent != NONE {
                owner[up.edge as usize] = id;
                if b.low_edge == NONE || up.capacity < tightest {
                    tightest = up.capacity;
                    b.low_edge = up.edge;
                }
                if up.capacity == tightest {
                    b.high_edge = up.edge;
                }
                b.parent = index[up.parent as usize];
                if b.parent != NONE {
                    break;
                }
                up = wires[up.parent as usize];
            }
            if b.parent != NONE {
                b.capacity = tightest.min(2 * MAX_TOTAL) as i64;
            }
            branches.push(b);
        }
        Self {
            index,
            branches,
            roots,
            owner,
        }
    }
}
