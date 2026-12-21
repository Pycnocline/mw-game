//! Rules that cut a bus (plain blocks may not turn, stretches have a span
//! limit) and the node list shared with the remote upkeep client.

use super::bus::MAX_SPAN;
use mw_power::Power;
use mw_world::{BlockPos, Face};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// Constant draw of each end of a paired remote link, units per second.
pub const REMOTE_UPKEEP: Power = 200;

/// Grid nodes of live remote ends. The factory rewrites them on every network
/// build; the plant's upkeep client reads them when it asks for power.
#[derive(Clone, Default)]
pub(crate) struct Upkeep {
    nodes: Arc<Mutex<Vec<usize>>>,
    /// Whether the plant already has the client reading `nodes`.
    pub(crate) installed: bool,
}

impl Upkeep {
    pub(super) fn set(&self, nodes: Vec<usize>) {
        *self.nodes.lock().unwrap_or_else(|e| e.into_inner()) = nodes;
    }

    pub(crate) fn handle(&self) -> Arc<Mutex<Vec<usize>>> {
        self.nodes.clone()
    }
}

/// Bus blocks whose links are cut: a plain block that turns or branches, and
/// every block of a plain stretch longer than [`MAX_SPAN`] between relays.
pub(super) fn broken_runs(lines: &BTreeMap<BlockPos, (Power, bool)>) -> BTreeSet<BlockPos> {
    let mut out = BTreeSet::new();
    let axes = [Face::PosX, Face::PosY, Face::PosZ];
    for (&pos, &(_, relay)) in lines {
        if relay {
            continue;
        }
        let used = axes
            .iter()
            .filter(|&&f| {
                lines.contains_key(&pos.neighbor(f))
                    || lines.contains_key(&pos.neighbor(f.opposite()))
            })
            .count();
        if used > 1 {
            out.insert(pos);
        }
    }
    for &axis in &axes {
        for (&pos, &(_, relay)) in lines {
            let before = lines.get(&pos.neighbor(axis.opposite()));
            // Start a stretch at a plain block whose backward neighbour is a
            // relay, a gap, or the start of the line.
            if relay || before.is_some_and(|&(_, r)| !r) {
                continue;
            }
            let mut run = vec![pos];
            let mut at = pos.neighbor(axis);
            while let Some(&(_, r)) = lines.get(&at) {
                if r {
                    break;
                }
                run.push(at);
                at = at.neighbor(axis);
            }
            if run.len() > MAX_SPAN {
                out.extend(run);
            }
        }
    }
    out
}
