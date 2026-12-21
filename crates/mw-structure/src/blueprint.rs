use mw_world::BlockId;

/// What a port cell carries, as in the structure design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortKind {
    ItemIn,
    ItemOut,
    FluidIn,
    FluidOut,
    Power,
    Supply,
    Exhaust,
}

/// What a cell must hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// A shell block, one of `allowed`; an `optional` shell cell may stay empty (air), like a chimney.
    Shell {
        allowed: Vec<BlockId>,
        optional: bool,
    },
    /// A port block, one of `allowed`; an `optional` port may stay empty (air).
    Port {
        kind: PortKind,
        allowed: Vec<BlockId>,
        optional: bool,
    },
}

/// One cell, at an offset from the controller when facing [`Facing::North`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub at: [i32; 3],
    pub slot: Slot,
}

/// A section that repeats `min..=max` times along `step`. Segment `k` holds
/// `cells` shifted by `step * k`; `tail` is shifted by `step * count`, so an end
/// cap always sits after the last segment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Telescope {
    pub step: [i32; 3],
    pub cells: Vec<Cell>,
    pub tail: Vec<Cell>,
    pub min: u32,
    pub max: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blueprint {
    pub id: String,
    /// Blocks that can be the controller; it sits at the origin.
    pub controllers: Vec<BlockId>,
    pub cells: Vec<Cell>,
    pub telescope: Option<Telescope>,
}

/// Horizontal direction the blueprint's "north" points to. The controller is the
/// pivot; every rotation is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    pub const ALL: [Facing; 4] = [Facing::North, Facing::East, Facing::South, Facing::West];

    /// Rotate an offset by this facing, 90 degrees about the vertical axis.
    pub fn rotate(self, v: [i32; 3]) -> [i32; 3] {
        let [x, y, z] = v;
        match self {
            Facing::North => [x, y, z],
            Facing::East => [-z, y, x],
            Facing::South => [-x, y, -z],
            Facing::West => [z, y, -x],
        }
    }
}

impl Blueprint {
    /// Largest distance from the controller on any axis, for the reach of changes.
    pub fn reach(&self) -> i32 {
        let max_n = self.telescope.as_ref().map_or(0, |t| t.max as i32);
        let mut r = 0;
        let mut see = |c: &Cell, shift: [i32; 3], n: i32| {
            for (a, &at) in c.at.iter().enumerate() {
                r = r.max((at + shift[a] * n).abs());
            }
        };
        self.cells.iter().for_each(|c| see(c, [0; 3], 0));
        if let Some(t) = &self.telescope {
            for n in 0..=max_n {
                t.cells.iter().for_each(|c| see(c, t.step, n));
                t.tail.iter().for_each(|c| see(c, t.step, n));
            }
        }
        r
    }
}
