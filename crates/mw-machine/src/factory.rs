use crate::cables::CableMap;
use crate::entities::{BlockEntities, Dropped};
use crate::plant::Plant;
use crate::power_blocks::PowerBlocks;
use mw_world::{World, WorldEvent};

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
    /// terminals, then rebuild the network once and re-attach everything. Items
    /// from removed machines come back as drops.
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        // Stone, dirt and the like never touch the network: skip the rebuild.
        let relevant = |id| {
            self.cables.is_cable(id) || self.machines.is_machine(id) || self.power.is_terminal(id)
        };
        let touches = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => relevant(old) || relevant(new),
            _ => true,
        });
        if !touches {
            return Vec::new();
        }
        self.cables.apply(world, events);
        // Provisional node 0 is replaced by `rewire` below, in the same call.
        let drops = self.machines.sync(&mut self.plant, |_| 0, events);
        self.power.sync(self.plant.grid_mut(), |_| 0, events);
        let mut terminals = self.machines.positions();
        terminals.extend(self.power.positions());
        let net = self.cables.network(&terminals);
        self.machines.rewire(&mut self.plant, &net);
        self.power.rewire(self.plant.grid_mut(), &net);
        drops
    }

    /// Advance machines, grid and clients together to `target_ms`.
    pub fn tick_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        self.plant.advance_to(target_ms)
    }
}
