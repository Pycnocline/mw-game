//! Terminals a host module owns at positions of its own blocks, such as the power port of a
//! formed multiblock. They join every network build and move with it, but they are not block
//! generators: the host decides when one exists and how its fuel or charge is fed, and keeps
//! its own state in its own save domain, so they never appear in [`PowerBlocks::energy_levels`].

use super::PowerBlocks;
use crate::Factory;
use mw_power::{ChargeMode, Energy, Grid, Port, Power, Source, SourceKind, Store};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// What a site terminal is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
    /// A grid source. A fuel source burns what the host adds to its buffer, a free source
    /// delivers the output the host sets.
    Source {
        /// Fuel or free.
        kind: SourceKind,
        /// Largest output, units per second.
        max_output: Power,
    },
    /// A grid store.
    Store {
        /// Capacity, milliunits.
        capacity: Energy,
        /// Loss while holding energy, units per second.
        leak: Power,
        /// Which sources may charge it.
        charge: ChargeMode,
    },
    /// Another port of the store registered at `of` by the same owner. It shares that
    /// store's energy, leak and power limit; tier and width are its own.
    StorePort {
        /// Position of the primary [`SiteKind::Store`].
        of: BlockPos,
    },
}

/// A site terminal's electrical description. Equal specs at one position keep the same terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteSpec {
    /// Energy tier of the port.
    pub tier: u8,
    /// Port width, in cables.
    pub width: u8,
    /// Lower value is drawn first.
    pub priority: u8,
    /// Source or store.
    pub kind: SiteKind,
}

#[derive(Clone, Copy)]
struct Entry {
    spec: SiteSpec,
    index: usize,
    /// The host module that owns the terminal; modules replace only their own.
    owner: &'static str,
}

/// Site terminals by position.
#[derive(Default)]
pub(super) struct Terminals(BTreeMap<BlockPos, Entry>);

impl Terminals {
    pub(super) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.0.keys().copied()
    }

    pub(super) fn contains(&self, pos: BlockPos) -> bool {
        self.0.contains_key(&pos)
    }

    pub(super) fn rewire(
        &self,
        attach: &BTreeMap<BlockPos, usize>,
        sources: &mut Vec<(usize, usize)>,
        stores: &mut Vec<(usize, usize)>,
    ) {
        for (pos, e) in &self.0 {
            let Some(&node) = attach.get(pos) else {
                continue;
            };
            match e.spec.kind {
                SiteKind::Source { .. } => sources.push((e.index, node)),
                SiteKind::Store { .. } | SiteKind::StorePort { .. } => stores.push((e.index, node)),
            }
        }
    }
}

impl PowerBlocks {
    pub(crate) fn is_site_terminal(&self, pos: BlockPos) -> bool {
        self.site.contains(pos)
    }

    /// The grid source index of the site terminal at `pos`, if it is a source.
    pub fn site_source(&self, pos: BlockPos) -> Option<usize> {
        let e = self.site.0.get(&pos)?;
        matches!(e.spec.kind, SiteKind::Source { .. }).then_some(e.index)
    }

    /// The grid store index of the site terminal at `pos`, if it is a store.
    pub fn site_store(&self, pos: BlockPos) -> Option<usize> {
        let e = self.site.0.get(&pos)?;
        matches!(
            e.spec.kind,
            SiteKind::Store { .. } | SiteKind::StorePort { .. }
        )
        .then_some(e.index)
    }

    /// Replace the set of site terminals. Terminals whose position and spec are unchanged keep their
    /// index and their fuel or charge; removed or changed ones are retired and return what they
    /// held. Returns the retired terminals as `(position, energy)` and whether the set changed.
    fn replace_site(
        &mut self,
        grid: &mut Grid,
        owner: &'static str,
        want: &[(BlockPos, SiteSpec)],
    ) -> (Vec<(BlockPos, Energy)>, bool) {
        let want: BTreeMap<BlockPos, SiteSpec> = want.iter().copied().collect();
        let mut retired = Vec::new();
        let mut changed = false;
        let stale = |p: &BlockPos, e: &Entry| e.owner == owner && want.get(p) != Some(&e.spec);
        // An extra port goes with its primary, even when its own spec did not change.
        let orphan = |e: &Entry| match e.spec.kind {
            SiteKind::StorePort { of } => self.site.0.get(&of).is_none_or(|p| stale(&of, p)),
            _ => false,
        };
        let gone: Vec<BlockPos> = self
            .site
            .0
            .iter()
            .filter(|(p, e)| e.owner == owner && (stale(p, e) || orphan(e)))
            .map(|(p, _)| *p)
            .collect();
        for pos in gone {
            let e = self.site.0.remove(&pos).expect("listed above");
            let held = match e.spec.kind {
                SiteKind::Source { .. } => grid.retire_source(e.index),
                SiteKind::Store { .. } | SiteKind::StorePort { .. } => grid.retire_store(e.index),
            };
            retired.push((pos, held));
            changed = true;
        }
        // Primaries first, so that every extra port finds the store it belongs to.
        let mut want: Vec<_> = want.into_iter().collect();
        want.sort_by_key(|(_, s)| matches!(s.kind, SiteKind::StorePort { .. }));
        for (pos, spec) in want {
            if self.site.0.contains_key(&pos) {
                continue;
            }
            let primary = match spec.kind {
                SiteKind::StorePort { of } => match self.site.0.get(&of) {
                    Some(e)
                        if e.owner == owner && matches!(e.spec.kind, SiteKind::Store { .. }) =>
                    {
                        Some(e.index)
                    }
                    _ => continue,
                },
                _ => None,
            };
            let port = Port {
                node: 0,
                tier: spec.tier,
                width: spec.width,
                seq: self.next_seq,
            };
            self.next_seq += 1;
            let index = match spec.kind {
                SiteKind::Source { kind, max_output } => grid.add_source(Source {
                    port,
                    kind,
                    priority: spec.priority,
                    max_output,
                }),
                SiteKind::Store {
                    capacity,
                    leak,
                    charge,
                } => grid.add_store(Store {
                    port,
                    capacity,
                    leak,
                    charge,
                    priority: spec.priority,
                    shared: None,
                }),
                SiteKind::StorePort { .. } => {
                    grid.add_store_port(primary.expect("checked above"), port)
                }
            };
            self.site.0.insert(pos, Entry { spec, index, owner });
            changed = true;
        }
        self.layout = std::sync::Arc::default();
        (retired, changed)
    }
}

impl Factory {
    /// Make the grid terminals of host-owned positions match `want`, then rebuild the network once
    /// if the set changed. See [`PowerBlocks::site_source`] for the indices. Returns the energy that
    /// retired terminals still held, by position, so the host can keep or drop it.
    /// This is the set of the unnamed owner; modules that share a factory use
    /// [`Self::set_site_terminals_for`] with their own name so they never retire each other's.
    pub fn set_site_terminals(&mut self, want: &[(BlockPos, SiteSpec)]) -> Vec<(BlockPos, Energy)> {
        self.set_site_terminals_for("", want)
    }

    /// Like [`Self::set_site_terminals`], but only the terminals registered under `owner` are
    /// replaced. A position another owner holds is left alone and `want` entries on it are ignored.
    pub fn set_site_terminals_for(
        &mut self,
        owner: &'static str,
        want: &[(BlockPos, SiteSpec)],
    ) -> Vec<(BlockPos, Energy)> {
        let grid = self.plant.grid_mut();
        grid.defer_topology();
        let (retired, changed) = self.power.replace_site(grid, owner, want);
        if !changed {
            grid.finish_topology();
        } else {
            let mut base = self.machines.positions();
            base.extend(self.power.positions());
            self.connect_cables(&base);
        }
        retired
    }
}
