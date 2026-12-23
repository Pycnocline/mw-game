//! Dispatch signal ports, relay and cluster; the panel and remote access.

use crate::logistics_misc_1::LINE_MAX_CELLS;
use crate::{Cell, ItemId};
use mw_coord::coord;
use std::collections::BTreeMap;

/// Strongest signal.
pub const SIGNAL_MAX: u8 = 15;
/// Cells one dispatch relay adds to the line length.
pub const RELAY_CELLS: u32 = 64;
/// Relays one dispatch console takes.
pub const RELAYS_MAX: u32 = 2;
/// Line plugs one cluster cell holds.
pub const CLUSTER_PLUGS: usize = 4;
/// Reach of the remote accessor, in cells (largest axis distance).
pub const REMOTE_RANGE: i32 = 64;

/// The signal input port: an outside strength (0 to 15) enters the console.
/// `None` above 15.
pub fn signal_in(raw: u32) -> Option<u8> {
    u8::try_from(raw).ok().filter(|v| *v <= SIGNAL_MAX)
}

/// The signal output port: a program node result, capped at 15.
pub fn signal_out(result: u32) -> u8 {
    result.min(u32::from(SIGNAL_MAX)) as u8
}

/// Longest dispatch line with `relays` relays; `None` above [`RELAYS_MAX`].
pub fn line_max_cells(relays: u32) -> Option<u32> {
    (relays <= RELAYS_MAX).then(|| LINE_MAX_CELLS + RELAY_CELLS * relays)
}

/// A cluster cell: up to [`CLUSTER_PLUGS`] line plugs, each keeping its own
/// name and group.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cluster {
    plugs: Vec<(String, u32)>,
}

impl Cluster {
    /// Adds a plug; `false` when the cell is full.
    pub fn add(&mut self, name: &str, group: u32) -> bool {
        if self.plugs.len() >= CLUSTER_PLUGS {
            return false;
        }
        self.plugs.push((name.to_owned(), group));
        true
    }

    /// The plugs: name and group.
    pub fn plugs(&self) -> &[(String, u32)] {
        &self.plugs
    }
}

/// Item totals across the containers on one line number, as the panel
/// lists them (sorted by item). Read only.
pub fn panel_totals(containers: &[Vec<(ItemId, u32)>]) -> Vec<(ItemId, u32)> {
    let mut sum: BTreeMap<ItemId, u32> = BTreeMap::new();
    for (item, n) in containers.iter().flatten() {
        *sum.entry(*item).or_default() += n;
    }
    sum.into_iter().filter(|(_, n)| *n > 0).collect()
}

/// One pull request from the panel: at most what the totals show.
pub fn panel_pull(totals: &[(ItemId, u32)], item: ItemId, n: u32) -> u32 {
    totals
        .iter()
        .find(|t| t.0 == item)
        .map_or(0, |t| t.1.min(n))
}

/// The remote window: shows and operates one bound container in the
/// player's screen. It has no pipe access.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteWindow {
    bound: Option<Cell>,
}

impl RemoteWindow {
    /// Binds the container at `cell`.
    pub fn bind(&mut self, cell: Cell) {
        self.bound = Some(cell);
    }

    /// The container to show, `None` while unbound.
    pub fn target(&self) -> Option<Cell> {
        self.bound
    }

    /// Whether pipes and covers may reach the container through the window.
    pub fn pipe_access(&self) -> bool {
        false
    }
}

/// The hand-held accessor: opens a bound container within [`REMOTE_RANGE`]
/// cells in the same zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteAccessor {
    bound: Option<Cell>,
}

impl RemoteAccessor {
    /// Binds the container at `cell`.
    pub fn bind(&mut self, cell: Cell) {
        self.bound = Some(cell);
    }

    /// The container to open for a player at `player`, `None` when unbound,
    /// out of reach or in another zone.
    pub fn open(&self, player: Cell, same_zone: bool) -> Option<Cell> {
        let cell = self.bound?;
        let near = (0..3).all(|i| (cell[i] - player[i]).abs() <= coord(REMOTE_RANGE));
        (same_zone && near).then_some(cell)
    }
}
