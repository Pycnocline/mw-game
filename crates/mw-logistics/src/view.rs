//! Read-only placement of cargo for drawing. Integer cells and thousandths,
//! so the client decides how to turn them into coordinates.

use crate::belt::Line;
use crate::{Cell, Stack};

/// A packet drawn inside one cell of the route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub cell: Cell,
    /// Neighbour cell it came from. `None` at the entry.
    pub from: Option<Cell>,
    /// Neighbour cell it is heading to. `None` at the last segment.
    pub to: Option<Cell>,
    /// Progress through the cell, 0 at the entry edge to 1000 at the exit.
    pub permille: u32,
    /// Milliseconds the packet needs to cross this cell.
    pub service_ms: u32,
    pub stack: Stack,
}

/// Places every packet on `route`, where segment `i` sits in `route[i]`.
/// Packets in segments beyond the route are skipped.
pub fn place(line: &Line, route: &[Cell]) -> Vec<Placement> {
    line.packets()
        .filter_map(|p| {
            let cell = *route.get(p.segment)?;
            Some(Placement {
                cell,
                from: p.segment.checked_sub(1).map(|i| route[i]),
                to: route.get(p.segment + 1).copied(),
                permille: p.permille,
                service_ms: p.service_ms,
                stack: p.stack,
            })
        })
        .collect()
}
