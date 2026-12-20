//! World events and industrial settlement on the same game clock.
use crate::cables::CableMap;
use crate::entities::{BlockEntities, Dropped};
use crate::faces::MachineFace;
use crate::gate::Gate;
use crate::plant::Plant;
use crate::power_blocks::PowerBlocks;
use crate::power_view::{GeneratorView, StorageView};
use crate::recipe::ItemId;
use crate::{Machine, Recipe};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::store::ItemStore;
use mw_logistics::store::Tank;
use mw_world::{BlockPos, World, WorldEvent};
use std::sync::{Arc, RwLock};

/// The factory side of a world: cable blocks, machine blocks, generator and
/// storage blocks, and the plant that runs them on one integer clock.
///
/// The owner of the world drains its events and passes them to
/// [`Factory::on_events`], then calls [`Factory::tick_to`] with the game time.
/// Nothing here reads a wall clock, so the same events and times give the same
/// factory however often the owner calls.
pub struct Factory {
    pub cables: CableMap,
    pub machines: BlockEntities,
    pub power: PowerBlocks,
    pub plant: Plant,
}

impl Factory {
    pub fn new(plant: Plant) -> Self {
        Self {
            cables: CableMap::default(),
            machines: BlockEntities::default(),
            power: PowerBlocks::default(),
            plant,
        }
    }

    /// Follow block changes: update cables, create and remove machines and power
    /// terminals, then apply a local cable edit or rebuild the network once.
    /// Items from removed machines come back as drops.
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        // Stone, dirt and the like never touch the network: skip the rebuild.
        let relevant = |id| {
            self.cables.is_cable(id) || self.machines.is_machine(id) || self.power.is_terminal(id)
        };
        let touches = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => relevant(old) || relevant(new),
            _ => true,
        });
        // A block over a panel changes its output without touching the network.
        self.power.refresh_sky(world, events);
        if !touches || self.try_cable_edit(events) {
            return Vec::new();
        }
        self.cables.apply(world, events);
        // Provisional node 0 is replaced by `rewire` below, in the same call.
        let drops = self.machines.sync(&mut self.plant, |_| 0, events);
        self.power.sync(self.plant.grid_mut(), |_| 0, events);
        let mut terminals = self.machines.positions();
        terminals.extend(self.power.positions());
        self.connect_cables(&terminals);
        self.power.refresh_sky(world, events);
        drops
    }

    /// Put an item line under the driver. It runs with the grid and the machines
    /// on the same clock; a motor pump draws its power from the grid.
    pub fn add_item_link(&mut self, link: ItemLink) -> usize {
        self.plant.add_client(Box::new(link))
    }

    /// Put a fluid line under the driver.
    pub fn add_fluid_link(&mut self, link: FluidLink) -> usize {
        self.plant.add_client(Box::new(link))
    }

    /// A shared end for a link, backed by the machine with this plant id. `outputs`
    /// lists the items worth pulling from it, best first. `None` for an unknown id.
    pub fn machine_face(&self, id: usize, outputs: Vec<ItemId>) -> Option<Shared<dyn ItemStore>> {
        let face = MachineFace::new(self.plant.machine_handle(id)?, outputs);
        Some(Arc::new(RwLock::new(face)))
    }

    /// A shared handle on one fluid tank of the machine with this plant id, for
    /// the ends of a [`FluidLink`]. `output` picks the output tanks, otherwise the
    /// input tanks; `index` is the tank's position, the same one recipes use.
    pub fn machine_tank(&self, id: usize, output: bool, index: usize) -> Option<Shared<Tank>> {
        let m = self.plant.machine_handle(id)?.upgrade()?;
        let m = m.read().unwrap_or_else(|e| e.into_inner());
        let tanks = if output { &m.tanks_out } else { &m.tanks_in };
        tanks.get(index).cloned()
    }

    /// Hand the world's source gate to every machine, existing and future.
    pub fn set_gate(&mut self, gate: Gate) {
        self.machines.set_gate(&mut self.plant, gate);
    }

    /// Window model of the generator block at `pos`.
    pub fn generator_view(&self, pos: BlockPos) -> Option<GeneratorView> {
        self.power
            .generator_view(self.plant.grid(), self.plant.flows(), pos)
    }

    /// Window model of the battery block at `pos`.
    pub fn storage_view(&self, pos: BlockPos) -> Option<StorageView> {
        self.power
            .storage_view(self.plant.grid(), self.plant.flows(), pos)
    }

    /// Advance machines, grid and clients together to `target_ms`.
    pub fn tick_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        self.tick_segments(target_ms, Plant::advance_to)
    }

    /// 沿用日照与工厂事件边界。按机器编号为有空槽、无待开工批次的机器
    /// 选择配方和批数。策略只读库存，普通手工工厂仍用 [`Self::tick_to`]。
    pub fn tick_with_orders(
        &mut self,
        target_ms: u64,
        orders: impl Fn(usize, &Machine) -> Option<(Recipe, u64)>,
    ) -> Result<(), &'static str> {
        if target_ms <= self.plant.now_ms() {
            return self.plant.advance_events(target_ms, Some(&orders));
        }
        self.tick_segments(target_ms, |plant, next| {
            plant.advance_events(next, Some(&orders))
        })
    }

    /// Advance on the caller's pages, keeping the same sunlight boundaries as
    /// [`Factory::tick_to`]. Unsupported loads use the ordinary event driver.
    pub fn tick_parallel(
        &mut self,
        target_ms: u64,
        pool: &impl mw_power::PageExecutor,
        page_size: usize,
    ) -> Result<(), &'static str> {
        if page_size == 0 || target_ms < self.plant.now_ms() {
            return Err("invalid target or page size");
        }
        self.tick_segments(target_ms, |plant, next| {
            plant.advance_parallel(next, pool, page_size).map(|_| ())
        })
    }

    fn tick_segments(
        &mut self,
        target_ms: u64,
        advance: impl Fn(&mut Plant, u64) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if !self.power.has_sun() {
            return advance(&mut self.plant, target_ms);
        }
        // Sun-driven sources change output on whole seconds of game time, so the
        // result does not depend on how the caller slices the span.
        let mut t = self.plant.now_ms();
        while t < target_ms {
            let second = t / 1000 * 1000;
            self.power.apply_free(self.plant.grid_mut(), second);
            let next = second.saturating_add(1000).min(target_ms);
            advance(&mut self.plant, next)?;
            t = next;
        }
        Ok(())
    }
}
