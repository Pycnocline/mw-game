//! World-condition gates and manual/signal valve wiring on [`Factory`].
//!
//! Water-surface and daylight checks derive purely from world block events and
//! integer game time, so every update frequency and host agrees on machine state.

use crate::entities::BlockEntities;
use crate::factory::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent};
use std::collections::BTreeSet;

/// 六个正交邻格偏移。
const FACES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// A world condition a machine block needs before it can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldInput {
    /// Needs an adjacent liquid block representing a water surface.
    WaterSurface,
    /// Needs daytime on the factory clock ([`crate::solar::is_daylight`]).
    Daylight,
}

impl WorldInput {
    /// Parse a content key (`water_surface` or `daylight`).
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "water_surface" => Some(Self::WaterSurface),
            "daylight" => Some(Self::Daylight),
            _ => None,
        }
    }
}

impl BlockEntities {
    /// 给机器方块设运行所需的世界条件（水面或白天）。
    pub fn set_world_input(&mut self, block: BlockId, input: WorldInput) {
        self.world_inputs.insert(block, input);
    }

    /// 将机器方块标记为手动/信号控制（默认关闭）。
    pub fn set_controlled(&mut self, block: BlockId, controlled: bool) {
        if controlled {
            self.controlled.insert(block);
        } else {
            self.controlled.remove(&block);
        }
    }

    pub(crate) fn has_water_machines(&self) -> bool {
        !self.water_machines.is_empty()
    }

    pub(crate) fn has_daylight_machines(&self) -> bool {
        !self.daylight_machines.is_empty()
    }

    pub(crate) fn water_machines(&self) -> Vec<BlockPos> {
        self.water_machines.iter().copied().collect()
    }

    pub(crate) fn daylight_machines(&self) -> Vec<BlockPos> {
        self.daylight_machines.iter().copied().collect()
    }

    pub(crate) fn take_pending_world(&mut self) -> Vec<BlockPos> {
        std::mem::take(&mut self.pending_world)
            .into_iter()
            .collect()
    }

    pub(crate) fn track_world_machine(&mut self, pos: BlockPos, input: Option<WorldInput>) {
        if let Some(input) = input {
            self.pending_world.insert(pos);
            match input {
                WorldInput::WaterSurface => {
                    self.water_machines.insert(pos);
                }
                WorldInput::Daylight => {
                    self.daylight_machines.insert(pos);
                }
            }
        }
    }

    pub(crate) fn untrack_world_machine(&mut self, pos: BlockPos) {
        self.water_machines.remove(&pos);
        self.daylight_machines.remove(&pos);
        self.pending_world.remove(&pos);
    }
}

fn is_water_surface(world: &dyn BlockAccess, liquids: &BTreeSet<BlockId>, p: BlockPos) -> bool {
    let Some(block) = world.block(p) else {
        return false;
    };
    if !liquids.contains(&block) {
        return false;
    }
    // 紧邻上方不是液体才算水面（泵坐在水面上时上方是泵本身，也算水面）。
    p.y.checked_add(1)
        .and_then(|y| world.block(BlockPos::new(p.x, y, p.z)))
        .is_none_or(|above| !liquids.contains(&above))
}

/// Whether `pos` touches at least one registered liquid block that forms a surface.
pub(crate) fn has_adjacent_water_surface(
    world: &dyn BlockAccess,
    liquids: &BTreeSet<BlockId>,
    pos: BlockPos,
) -> bool {
    if liquids.is_empty() {
        return false;
    }
    FACES
        .into_iter()
        .any(|d| is_water_surface(world, liquids, pos.offset(d)))
}

fn touches_water_surface(pos: BlockPos, event: &WorldEvent) -> bool {
    match *event {
        WorldEvent::BlockChanged { pos: p, .. } => {
            (p.x - pos.x).abs() <= 1
                && (p.z - pos.z).abs() <= 1
                && p.y >= pos.y - 1
                && p.y <= pos.y + 2
        }
        WorldEvent::ChunkLoaded(c) => {
            let here = pos.chunk();
            (c.x - here.x).abs() <= 1 && (c.y - here.y).abs() <= 1 && (c.z - here.z).abs() <= 1
        }
        WorldEvent::ChunkUnloaded(_) => false,
    }
}

impl Factory {
    /// Whether a manually/signal controlled valve stands at `pos`.
    pub fn is_valve_at(&self, pos: BlockPos) -> bool {
        self.machines
            .machine_at(pos)
            .is_some_and(|id| self.plant.machine(id).is_controlled())
    }

    /// Effective open state of the controlled valve at `pos`, or `None` if absent.
    pub fn valve_open(&self, pos: BlockPos) -> Option<bool> {
        let id = self.machines.machine_at(pos)?;
        let m = self.plant.machine(id);
        m.is_controlled().then_some(m.effective_open())
    }

    /// Set the manual open/close toggle of the valve at `pos`. Returns the effective state.
    pub fn set_valve_open(&mut self, pos: BlockPos, open: bool) -> Option<bool> {
        let id = self.machines.machine_at(pos)?;
        if !self.plant.machine(id).is_controlled() {
            return None;
        }
        let mut m = self.plant.machine_mut(id);
        m.set_valve_open(open);
        Some(m.effective_open())
    }

    /// Flip the manual open/close toggle of the valve at `pos`. Returns the effective state.
    pub fn toggle_valve(&mut self, pos: BlockPos) -> Option<bool> {
        let id = self.machines.machine_at(pos)?;
        let current = {
            let m = self.plant.machine(id);
            m.is_controlled().then_some(m.valve_open())?
        };
        self.set_valve_open(pos, !current)
    }

    /// Re-evaluate water-surface and newly placed daylight machines after world events.
    pub(crate) fn refresh_world_inputs(&mut self, world: &World, events: &[WorldEvent]) {
        let now_ms = self.plant.now_ms();
        let pending = self.machines.take_pending_world();
        if pending.is_empty() && !self.machines.has_water_machines() {
            return;
        }
        let mut updates = Vec::new();
        for pos in pending {
            let Some(id) = self.machines.machine_at(pos) else {
                continue;
            };
            let blocked = match self.plant.machine(id).world_input() {
                Some(WorldInput::WaterSurface) => {
                    !has_adjacent_water_surface(world, self.power.liquids(), pos)
                }
                Some(WorldInput::Daylight) => !crate::solar::is_daylight(now_ms),
                None => continue,
            };
            updates.push((id, blocked));
        }
        if !events.is_empty() && self.machines.has_water_machines() {
            let liquids = self.power.liquids();
            for pos in self.machines.water_machines() {
                if !events.iter().any(|e| touches_water_surface(pos, e)) {
                    continue;
                }
                let Some(id) = self.machines.machine_at(pos) else {
                    continue;
                };
                updates.push((id, !has_adjacent_water_surface(world, liquids, pos)));
            }
        }
        for (id, blocked) in updates {
            if self.plant.machine(id).world_blocked != blocked {
                self.plant.machine_mut(id).world_blocked = blocked;
            }
        }
    }

    /// Sync all daylight-gated machines to `now_ms`, only touching machines whose flag flips.
    pub(crate) fn sync_daylight(&mut self, now_ms: u64) {
        let blocked = !crate::solar::is_daylight(now_ms);
        for pos in self.machines.daylight_machines() {
            let Some(id) = self.machines.machine_at(pos) else {
                continue;
            };
            if self.plant.machine(id).world_blocked != blocked {
                self.plant.machine_mut(id).world_blocked = blocked;
            }
        }
    }

    /// Advance `plant` to `target_ms`, slicing on sun and daylight boundaries.
    pub(crate) fn advance_segmented(
        &mut self,
        target_ms: u64,
        mut advance: impl FnMut(&mut crate::Plant, u64) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let has_sun = self.power.has_sun();
        let has_daylight = self.machines.has_daylight_machines();
        if !has_sun && !has_daylight {
            return advance(&mut self.plant, target_ms);
        }
        if has_daylight && target_ms <= self.plant.now_ms() {
            self.sync_daylight(self.plant.now_ms());
            return advance(&mut self.plant, target_ms);
        }
        let mut t = self.plant.now_ms();
        while t < target_ms {
            if has_daylight {
                self.sync_daylight(t);
            }
            let mut next = target_ms;
            if has_sun {
                let second = t / 1000 * 1000;
                let changed = self.power.free_changes(self.plant.grid(), second);
                if !changed.is_empty() {
                    let grid = self.plant.grid_mut();
                    for (source, power) in changed {
                        grid.set_free_output(source, power);
                    }
                }
                next = next.min(second.saturating_add(1000));
            }
            if has_daylight {
                next = next.min(crate::solar::next_daylight_edge_ms(t));
            }
            advance(&mut self.plant, next)?;
            t = next;
        }
        Ok(())
    }
}
