use crate::blueprint::{Blueprint, Cell, Facing, PortKind, Slot};
use mw_world::{coord, BlockAccess, BlockId, BlockPos, AIR};

/// A cell that does not match: where, what was needed, what is there. `found` is
/// `None` where the chunk is not loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub pos: BlockPos,
    pub expected: Vec<BlockId>,
    pub found: Option<BlockId>,
}

/// A report lists at most this many mismatches, so a huge half-built structure
/// stays cheap to follow. Smaller and telescoping blueprints are never cut short,
/// and [`Structures::plan`](crate::Structures::plan) is complete for all of them.
pub const MAX_ISSUES: usize = 4096;

/// The mismatches of the closest attempt: the first [`MAX_ISSUES`] in blueprint
/// order, listed in position order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub facing: Facing,
    pub segments: u32,
    /// How many cells mismatch in all.
    pub total: usize,
    pub issues: Vec<Issue>,
}

/// A structure that is complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formed {
    pub facing: Facing,
    /// Telescoping segments built, 0 when the blueprint has none.
    pub segments: u32,
    /// Every cell of the structure, controller included, in position order.
    pub cells: Vec<BlockPos>,
    /// Port cells, in position order.
    pub ports: Vec<(BlockPos, PortKind)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    Formed(Formed),
    Broken(Report),
}

/// Does `found` (`None` where not loaded) satisfy `slot`?
/// 可空的外壳格是装饰（烟囱）：放了允许的方块就成为结构的一部分，别的方块（山坡里的石头、
/// 邻近的建筑）不碍事，只是不算它的一部分。可空的口位仍只认空气或口方块。
pub(crate) fn accepts(slot: &Slot, found: Option<BlockId>) -> bool {
    let (Slot::Shell { allowed, .. } | Slot::Port { allowed, .. }) = slot;
    found.is_some_and(|b| {
        allowed.contains(&b)
            || match slot {
                Slot::Shell { optional, .. } => *optional,
                Slot::Port { optional, .. } => *optional && b == AIR,
            }
    })
}

pub(crate) fn at(origin: BlockPos, facing: Facing, v: [i32; 3]) -> BlockPos {
    let [x, y, z] = facing.rotate(v);
    BlockPos::new(
        origin.x + coord(x),
        origin.y + coord(y),
        origin.z + coord(z),
    )
}

/// The cells a structure with `n` segments needs, as offsets facing north, with
/// nothing copied.
fn cells_for(bp: &Blueprint, n: u32) -> impl Iterator<Item = ([i32; 3], &Slot)> {
    let shifted = |c: &'_ Cell, step: [i32; 3], k: i32| {
        std::array::from_fn(|axis| c.at[axis] + step[axis] * k)
    };
    let fixed = bp.cells.iter().map(|c| (c.at, &c.slot));
    let telescope = bp.telescope.iter().flat_map(move |t| {
        let body = (0..n as i32).flat_map(move |k| {
            t.cells
                .iter()
                .map(move |c| (shifted(c, t.step, k), &c.slot))
        });
        let tail = t.tail.iter();
        body.chain(tail.map(move |c| (shifted(c, t.step, n as i32), &c.slot)))
    });
    fixed.chain(telescope)
}

/// One way to build the structure: which way it faces and how long it is.
#[derive(Clone, Copy)]
struct Attempt<'a> {
    bp: &'a Blueprint,
    origin: BlockPos,
    facing: Facing,
    segments: u32,
    world: &'a dyn BlockAccess,
}

impl<'a> Attempt<'a> {
    /// Cells that do not match, controller first: where, what is allowed there,
    /// what is there. Lazy, so a caller can stop at the first one.
    fn mismatches(self) -> impl Iterator<Item = (BlockPos, &'a [BlockId], Option<BlockId>)> {
        let Self { bp, origin, .. } = self;
        let here = self.world.block(origin);
        let controller = (!here.is_some_and(|b| bp.controllers.contains(&b))).then_some((
            origin,
            bp.controllers.as_slice(),
            here,
        ));
        let cells = cells_for(bp, self.segments).filter_map(move |(offset, slot)| {
            let pos = at(origin, self.facing, offset);
            let found = self.world.block(pos);
            let (Slot::Shell { allowed, .. } | Slot::Port { allowed, .. }) = slot;
            (!accepts(slot, found)).then_some((pos, allowed.as_slice(), found))
        });
        controller.into_iter().chain(cells)
    }

    fn report(self) -> Report {
        // 伸缩蓝图只能整座重查，清单靠这份报告，不能截。
        let cap = match self.bp.telescope {
            Some(_) => usize::MAX,
            None => MAX_ISSUES,
        };
        let mut all = self.mismatches();
        let mut issues: Vec<Issue> = all
            .by_ref()
            .take(cap)
            .map(|(pos, expected, found)| Issue {
                pos,
                expected: expected.to_vec(),
                found,
            })
            .collect();
        let total = issues.len() + all.count();
        issues.sort_by_key(|i| i.pos);
        Report {
            facing: self.facing,
            segments: self.segments,
            total,
            issues,
        }
    }

    /// The structure this attempt describes, once nothing mismatches.
    fn formed(self) -> Formed {
        // 先收进数组再排序去重：几十万格时比逐个插进有序集合快得多。
        let mut all: Vec<BlockPos> = Vec::new();
        let mut ports = Vec::new();
        all.push(self.origin);
        for (offset, slot) in cells_for(self.bp, self.segments) {
            let pos = at(self.origin, self.facing, offset);
            let found = self.world.block(pos);
            if let Slot::Shell {
                allowed,
                optional: true,
            } = slot
            {
                // 可空的外壳格里是别的方块：不属于这个结构。
                if !found.is_some_and(|b| allowed.contains(&b) || b == AIR) {
                    continue;
                }
            }
            all.push(pos);
            if let Slot::Port { kind, .. } = slot {
                // An empty optional port is not a port yet.
                if found != Some(AIR) {
                    ports.push((pos, *kind));
                }
            }
        }
        ports.sort();
        all.sort_unstable();
        all.dedup();
        Formed {
            facing: self.facing,
            segments: self.segments,
            cells: all,
            ports,
        }
    }
}

/// Positions that must hold one of the listed blocks, controller first.
pub(crate) fn required(
    bp: &Blueprint,
    origin: BlockPos,
    facing: Facing,
    segments: u32,
) -> impl Iterator<Item = (BlockPos, &[BlockId])> {
    let cells = cells_for(bp, segments).filter_map(move |(offset, slot)| {
        let (Slot::Shell {
            allowed, optional, ..
        }
        | Slot::Port {
            allowed, optional, ..
        }) = slot;
        (!optional).then(|| (at(origin, facing, offset), allowed.as_slice()))
    });
    std::iter::once((origin, bp.controllers.as_slice())).chain(cells)
}

/// The description of a structure already known to be complete.
pub(crate) fn formed_at(
    bp: &Blueprint,
    origin: BlockPos,
    facing: Facing,
    world: &dyn BlockAccess,
) -> Formed {
    let attempt = Attempt {
        bp,
        origin,
        facing,
        segments: 0,
        world,
    };
    attempt.formed()
}

/// Is the structure of `bp` built around the controller at `origin`? Tries the
/// four facings in order and, for a telescoping section, the most segments that
/// fit. When nothing is complete the report is the attempt with the fewest
/// mismatches (the first such facing, the fewest segments), so the player sees
/// the shortest list of blocks to fix.
pub fn check(bp: &Blueprint, origin: BlockPos, world: &dyn BlockAccess) -> Check {
    let (min, max) = bp.telescope.as_ref().map_or((0, 0), |t| (t.min, t.max));
    // The closest attempt so far and how many mismatches it has.
    let mut best: Option<(usize, Attempt)> = None;
    for facing in Facing::ALL {
        for segments in (min..=max).rev() {
            let attempt = Attempt {
                bp,
                origin,
                facing,
                segments,
                world,
            };
            // Of the segment counts that fail, the shortest is the one to report;
            // a longer one only matters if nothing mismatches. Counting stops as
            // soon as the attempt can no longer be the answer.
            let limit = match &best {
                _ if segments != min => 1,
                Some((fewest, _)) => *fewest,
                None => usize::MAX,
            };
            let count = attempt.mismatches().take(limit).count();
            if count == 0 {
                return Check::Formed(attempt.formed());
            }
            if segments == min && count < limit {
                best = Some((count, attempt));
            }
        }
    }
    let (_, closest) = best.expect("at least one facing was tried");
    Check::Broken(closest.report())
}

/// Every position a structure of this shape looks at, controller first, in
/// blueprint order. A position the blueprint lists twice comes twice.
pub(crate) fn footprint(
    bp: &Blueprint,
    origin: BlockPos,
    facing: Facing,
    segments: u32,
) -> impl Iterator<Item = BlockPos> + '_ {
    let cells = cells_for(bp, segments).map(move |(offset, _)| at(origin, facing, offset));
    std::iter::once(origin).chain(cells)
}
