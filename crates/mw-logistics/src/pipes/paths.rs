//! Which packets must look for a new way after segments changed, and one
//! search for all that are bound for the same place.
use super::{Packet, Pipes};
use crate::route::{FastestPath, Routes};
use crate::{Blocked, Cell};
use std::collections::BTreeMap;

/// Packets of one size bound for one place that have no way to it.
struct Lost {
    /// How many were not asked for yet.
    left: usize,
    /// One of them found a way, so a search from the destination pays off. Packets
    /// behind a cut never get here: each looks around its own side only.
    connected: bool,
    near: Option<Routes>,
}

/// Searches shared by the packets of one step. Good only while the segments
/// stay the same.
pub(super) struct SharedWays(BTreeMap<(Cell, u32), Lost>);

impl SharedWays {
    /// The way a search from `at` would find, next hop last. `None` if the packet
    /// has to search for itself.
    pub(super) fn route(
        &mut self,
        pipes: &Pipes,
        at: Cell,
        packet: &Packet,
    ) -> Option<Result<Vec<Cell>, Blocked>> {
        let (to, count) = (packet.destination?, packet.stack.count);
        let lost = self.0.get_mut(&(to, count))?;
        lost.left = lost.left.saturating_sub(1);
        if lost.near.is_none() && lost.connected && lost.left > 0 {
            let search = FastestPath {
                segments: &pipes.segments,
                packet: count,
            };
            lost.near = Some(search.search_until(pipes, to, None, u64::MAX));
        }
        let near = lost.near.as_ref()?;
        Some(near.way_back(pipes, at).ok_or(Blocked::NoRoute))
    }

    pub(super) fn found(&mut self, to: Cell, count: u32) {
        if let Some(lost) = self.0.get_mut(&(to, count)) {
            lost.connected = true;
        }
    }
}

impl Pipes {
    pub(super) fn shared_ways(&self) -> SharedWays {
        let mut groups = BTreeMap::new();
        for (&at, t) in self.cargo.iter().filter(|(_, t)| t.route.is_empty()) {
            let Some(to) = t.packet.destination.filter(|&to| to != at) else {
                continue;
            };
            let lost = groups.entry((to, t.packet.stack.count)).or_insert(Lost {
                left: 0,
                connected: false,
                near: None,
            });
            lost.left += 1;
        }
        SharedWays(groups)
    }

    /// A segment went away. Ways that avoid it stay the fastest.
    pub(super) fn drop_paths_through(&mut self, at: Cell) {
        for t in self.cargo.values_mut().filter(|t| t.route.contains(&at)) {
            t.route.clear();
        }
    }

    /// Segments appeared since the last step. Only a way through one of them that
    /// is at least as fast as the present one can change the choice. One search
    /// from a new segment answers that for all packets of the same size. With few
    /// packets for the number of new segments, letting them search again is cheaper.
    pub(super) fn drop_slower_paths(&mut self) {
        let fresh = std::mem::take(&mut self.fresh);
        if fresh.is_empty() {
            return;
        }
        let mut groups = BTreeMap::<u32, Vec<(Cell, Cell, u64)>>::new();
        for (&from, t) in &self.cargo {
            let Some(&to) = t.route.first() else { continue };
            let cells = t.route.iter().chain([&from]);
            let left = cells.map(|c| u64::from(self.segments[c].service_ms)).sum();
            let group = groups.entry(t.packet.stack.count).or_default();
            group.push((from, to, left));
        }
        for (count, mut packets) in groups {
            let wide = |c: &&Cell| self.segments[*c].packet >= count;
            let cells: Vec<Cell> = fresh.iter().filter(wide).copied().collect();
            let again = cells.len() * 2 >= packets.len();
            let mut slower = Vec::new();
            for at in cells {
                if again || packets.is_empty() {
                    break;
                }
                let limit = packets.iter().map(|p| p.2).max().unwrap_or(0);
                let near = FastestPath {
                    segments: &self.segments,
                    packet: count,
                }
                .search_until(self, at, None, limit);
                let own = u64::from(self.segments[&at].service_ms);
                packets.retain(|&(from, to, left)| {
                    let (Some(a), Some(b)) = (near.time(from), near.time(to)) else {
                        return true;
                    };
                    // The new segment is counted at the end of both halves.
                    let keep = a + b - own > left;
                    if !keep {
                        slower.push(from);
                    }
                    keep
                });
            }
            if again && fresh.iter().any(|c| wide(&c)) {
                slower.extend(packets.iter().map(|p| p.0));
            }
            for from in slower {
                self.cargo.get_mut(&from).unwrap().route.clear();
            }
        }
    }
}
