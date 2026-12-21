use crate::blueprint::{Blueprint, Cell, Facing, PortKind, Slot};
use mw_world::{BlockAccess, BlockId, BlockPos, AIR};
use std::collections::BTreeSet;

/// A cell that does not match: where, what was needed, what is there. `found` is
/// `None` where the chunk is not loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub pos: BlockPos,
    pub expected: Vec<BlockId>,
    pub found: Option<BlockId>,
}

/// Every mismatch of the closest attempt, in position order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub facing: Facing,
    pub segments: u32,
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

fn at(origin: BlockPos, facing: Facing, v: [i32; 3]) -> BlockPos {
    let [x, y, z] = facing.rotate(v);
    BlockPos::new(origin.x + x, origin.y + y, origin.z + z)
}

fn shifted(c: &Cell, step: [i32; 3], n: i32) -> Cell {
    let mut c = c.clone();
    for (at, s) in c.at.iter_mut().zip(step) {
        *at += s * n;
    }
    c
}

/// The cells a structure with `n` segments needs.
fn cells_for(bp: &Blueprint, n: u32) -> Vec<Cell> {
    let mut all = bp.cells.clone();
    if let Some(t) = &bp.telescope {
        for k in 0..n as i32 {
            all.extend(t.cells.iter().map(|c| shifted(c, t.step, k)));
        }
        all.extend(t.tail.iter().map(|c| shifted(c, t.step, n as i32)));
    }
    all
}

/// Mismatches of `cells` placed at `origin` facing `facing`, plus the controller.
fn issues(
    bp: &Blueprint,
    cells: &[Cell],
    origin: BlockPos,
    facing: Facing,
    world: &dyn BlockAccess,
) -> Vec<Issue> {
    let mut out = Vec::new();
    let here = world.block(origin);
    if !here.is_some_and(|b| bp.controllers.contains(&b)) {
        out.push(Issue {
            pos: origin,
            expected: bp.controllers.clone(),
            found: here,
        });
    }
    for c in cells {
        let pos = at(origin, facing, c.at);
        let (allowed, optional) = match &c.slot {
            Slot::Shell { allowed, optional } => (allowed, *optional),
            Slot::Port {
                allowed, optional, ..
            } => (allowed, *optional),
        };
        let found = world.block(pos);
        // 可空的外壳格是装饰（烟囱）：放了允许的方块就成为结构的一部分，别的方块（山坡里的石头、
        // 邻近的建筑）不碍事，只是不算它的一部分。可空的口位仍只认空气或口方块。
        let ok = found.is_some_and(|b| {
            allowed.contains(&b)
                || match &c.slot {
                    Slot::Shell { .. } => optional,
                    Slot::Port { .. } => optional && b == AIR,
                }
        });
        if !ok {
            out.push(Issue {
                pos,
                expected: allowed.clone(),
                found,
            });
        }
    }
    out.sort_by_key(|i| i.pos);
    out
}

/// Is the structure of `bp` built around the controller at `origin`? Tries the
/// four facings in order and, for a telescoping section, the most segments that
/// fit. When nothing is complete the report is the attempt with the fewest
/// mismatches (the first such facing, the fewest segments), so the player sees
/// the shortest list of blocks to fix.
pub fn check(bp: &Blueprint, origin: BlockPos, world: &dyn BlockAccess) -> Check {
    let (min, max) = bp.telescope.as_ref().map_or((0, 0), |t| (t.min, t.max));
    let mut best: Option<Report> = None;
    for facing in Facing::ALL {
        for n in (min..=max).rev() {
            let cells = cells_for(bp, n);
            let found = issues(bp, &cells, origin, facing, world);
            if found.is_empty() {
                let mut all: BTreeSet<BlockPos> = BTreeSet::new();
                let mut ports = Vec::new();
                all.insert(origin);
                for c in &cells {
                    let pos = at(origin, facing, c.at);
                    if let Slot::Shell {
                        allowed,
                        optional: true,
                    } = &c.slot
                    {
                        // 可空的外壳格里是别的方块：不属于这个结构。
                        if !world
                            .block(pos)
                            .is_some_and(|b| allowed.contains(&b) || b == AIR)
                        {
                            continue;
                        }
                    }
                    all.insert(pos);
                    if let Slot::Port { kind, .. } = &c.slot {
                        // An empty optional port is not a port yet.
                        if world.block(pos) != Some(AIR) {
                            ports.push((pos, *kind));
                        }
                    }
                }
                ports.sort();
                return Check::Formed(Formed {
                    facing,
                    segments: n,
                    cells: all.into_iter().collect(),
                    ports,
                });
            }
            // Of the segment counts that fail, the shortest is the one to report.
            let keep = n == min;
            if keep && best.as_ref().is_none_or(|b| found.len() < b.issues.len()) {
                best = Some(Report {
                    facing,
                    segments: n,
                    issues: found,
                });
            }
        }
    }
    Check::Broken(best.expect("at least one facing was tried"))
}
