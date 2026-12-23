//! Fixed cable slots for one verified break and repair. The normal network
//! builder remains authoritative for changed terminals and larger edits.

use super::skeleton::CableIndex;
use crate::Factory;
use mw_world::{BlockId, BlockPos, Face, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Weak;

#[derive(Clone, Default)]
struct Junction {
    edges: [usize; 2],
    degree: u8,
}

impl Junction {
    fn add(&mut self, index: usize) {
        if let Some(edge) = self.edges.get_mut(usize::from(self.degree)) {
            *edge = index;
        }
        self.degree += 1;
    }
}

pub(super) struct Layout {
    nodes: CableIndex,
    joints: Vec<Junction>,
    removed: Option<(BlockPos, BlockId)>,
    grid: Weak<()>,
    sites: Weak<()>,
    machines: Weak<()>,
    power: Weak<()>,
}

impl Factory {
    pub(crate) fn connect_cables(&mut self, terminals: &[BlockPos]) {
        let mut all = terminals.to_vec();
        all.extend(self.cables.extra.keys());
        all.sort();
        all.dedup();
        self.cables.refresh_skeleton();
        let (mut net, nodes) = self.cables.indexed_network(&all, &self.machines.bodies);
        for (pos, node) in &mut self.cables.extra {
            *node = net.attach[pos];
        }
        let mut joints = vec![Junction::default(); net.nodes];
        // Original edge order is the tie-breaker for equal-length paths.
        for (index, edge) in net.links.iter().enumerate() {
            joints[edge.a].add(index);
            joints[edge.b].add(index);
        }
        // 链路、机器和端子全部换到新编号后只重算一次拓扑。
        self.machines.bind(&mut self.plant, &net.attach);
        let tiers = self.driven_tiers(&net);
        let grid = self.plant.grid_mut();
        grid.defer_topology();
        grid.set_network(net.nodes, std::mem::take(&mut net.links));
        self.power.bind(grid, &net, &tiers);
        grid.finish_topology();
        self.cables.layout = Some(Layout {
            nodes,
            joints,
            removed: None,
            grid: self.plant.grid().layout_token(),
            sites: self.plant.track_sites(),
            machines: self.machines.layout_token(),
            power: self.power.layout_token(),
        });
    }

    /// Tier of the machine on each node a wheel drives in `net`.
    pub fn driven_tiers(&self, net: &crate::Network) -> BTreeMap<usize, u8> {
        let driven: BTreeSet<usize> = net
            .driven
            .iter()
            .filter_map(|p| net.attach.get(p).copied())
            .collect();
        let mut tiers = BTreeMap::new();
        if driven.is_empty() {
            return tiers;
        }
        for (id, pos) in self.machines.attachments() {
            let node = net.attach.get(&pos).copied();
            if let Some(node) = node.filter(|n| driven.contains(n)) {
                tiers.insert(node, self.plant.machine(id).port.tier);
            }
        }
        tiers
    }

    /// Discard the optional index so the next wiring event rebuilds from the
    /// current cable map. This changes neither the world nor settled power.
    pub fn rebuild_cables(&mut self) {
        self.cables.layout = None;
    }

    /// Node for a present cable in the current factory layout. A single
    /// accepted break keeps the other slots stable. A full rebuild may
    /// reassign them. Persistent references should always use positions.
    pub fn cable_node(&self, pos: BlockPos) -> Option<usize> {
        let layout = self.cables.layout.as_ref()?;
        if !layout.grid.ptr_eq(&self.plant.grid().layout_token())
            || layout.removed.is_some_and(|(p, _)| p == pos)
        {
            return None;
        }
        layout.nodes.get(pos)
    }

    pub(crate) fn try_cable_edit(&mut self, events: &[WorldEvent]) -> bool {
        let &[WorldEvent::BlockChanged { pos, old, new }] = events else {
            return false;
        };
        let Some(layout) = &mut self.cables.layout else {
            return false;
        };
        // Public fields can be exchanged independently. An unchanged length
        // does not prove that the grid or the terminal bindings still match.
        if !layout.grid.ptr_eq(&self.plant.grid().layout_token())
            || !self.plant.sites_match(&layout.sites)
            || !layout.machines.ptr_eq(&self.machines.layout_token())
            || !layout.power.ptr_eq(&self.power.layout_token())
        {
            return false;
        }
        let Some(node) = layout.nodes.get(pos) else {
            return false;
        };
        let joint = &layout.joints[node];
        let occupied = |p| {
            self.machines.machine_at(p).is_some()
                || self.power.terminal(p).is_some()
                || self.power.is_site_terminal(p)
                || self.cables.extra.contains_key(&p)
                || self.machines.bodies.home(p).is_some()
                || self.cables.transformers.stands_at(p)
        };
        // A terminal may select a different face even on restoration. Check
        // all six adjacent positions, including those across chunk borders.
        if joint.degree != 2
            || occupied(pos)
            || Face::ALL.iter().any(|&f| occupied(pos.neighbor(f)))
            || self.cables.bus.touches(pos)
            || self.machines.has_parked(pos)
            || self.power.has_parked(pos)
            || [old, new]
                .iter()
                .any(|&id| self.machines.is_machine(id) || self.power.is_terminal(id))
            || self.cables.kinds.contains_key(&AIR)
        {
            return false;
        }
        match layout.removed {
            None if new == AIR => {
                let Some(kind) = self.cables.kinds.get(&old) else {
                    return false;
                };
                if self.cables.wires.at.get(&pos) != Some(kind)
                    || !self.plant.unplug_cable_block(node, joint.edges)
                {
                    return false;
                }
                self.cables.wires.set(pos, None);
                layout.removed = Some((pos, old));
            }
            Some(gap) if old == AIR && gap == (pos, new) => {
                if !self.plant.restore_cable_block(node, joint.edges) {
                    return false;
                }
                self.cables.wires.set(pos, Some(self.cables.kinds[&new]));
                layout.removed = None;
            }
            _ => return false,
        }
        layout.grid = self.plant.grid().layout_token();
        true
    }
}
