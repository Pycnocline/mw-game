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
use mw_world::{BlockId, BlockPos, ChunkPos, World, WorldEvent};
use std::collections::BTreeMap;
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
    /// Look variants (see `mw_world::glow`) to the block they look like.
    pub(crate) glow: std::collections::BTreeMap<BlockId, BlockId>,
}

impl Factory {
    pub fn new(plant: Plant) -> Self {
        Self {
            cables: CableMap::default(),
            machines: BlockEntities::default(),
            power: PowerBlocks::default(),
            plant,
            glow: Default::default(),
        }
    }

    /// Follow block changes: cables, machines, power terminals and the network,
    /// with a local cable edit where possible. Items from removed machines come back as drops.
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let drops = self.update_wiring(world, events);
        self.follow_controls(world, events);
        self.power.refresh_sky(world, events);
        if self.power.has_site_sources() {
            self.power
                .refresh_site(self.plant.grid_mut(), world, events);
        }
        drops
    }

    fn update_wiring(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        // A terrain unload leaves every production node resident. Only actual
        // wiring edits or a difference found on reload need a new topology.
        let relevant = |id| {
            self.cables.is_cable(id)
                || self.cables.is_transformer(id)
                || self.cables.is_diode(id)
                || self.cables.is_bus(id)
                || self.machines.is_machine(id)
                || self.power.is_terminal(id)
        };
        let edited = events.iter().any(|e| {
            matches!(*e, WorldEvent::BlockChanged { old, new, .. }
                if relevant(old) || relevant(new))
        });
        if !edited
            && !events
                .iter()
                .any(|e| matches!(e, WorldEvent::ChunkLoaded(_)))
        {
            return Vec::new();
        }
        if self.try_cable_edit(events) {
            return Vec::new();
        }
        let changed = self.cables.apply(world, events);
        if !changed && !edited {
            return Vec::new();
        }
        // Provisional node 0 is replaced by `rewire` below, in the same call.
        let drops = self.machines.sync(&mut self.plant, |_| 0, events);
        // One batch may add thousands of terminals. `connect_cables` settles the
        // topology once, after every one of them has its node.
        let grid = self.plant.grid_mut();
        grid.defer_topology();
        self.power.sync(grid, |_| 0, events);
        let mut terminals = self.machines.positions();
        terminals.extend(self.power.positions());
        self.connect_cables(&terminals);
        self.refresh_fuel_feeds();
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
        let face = MachineFace::new(self.plant.face_handle(id)?, outputs);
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

    pub(crate) fn tick_segments(
        &mut self,
        target_ms: u64,
        mut advance: impl FnMut(&mut Plant, u64) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if !self.power.has_sun() {
            return advance(&mut self.plant, target_ms);
        }
        // Sun-driven sources change output on whole seconds of game time, so the
        // result does not depend on how the caller slices the span.
        let mut t = self.plant.now_ms();
        while t < target_ms {
            let second = t / 1000 * 1000;
            let changed = self.power.free_changes(self.plant.grid(), second);
            if !changed.is_empty() {
                let grid = self.plant.grid_mut();
                for (source, power) in changed {
                    grid.set_free_output(source, power);
                }
            }
            let next = second.saturating_add(1000).min(target_ms);
            advance(&mut self.plant, next)?;
            t = next;
        }
        Ok(())
    }
}

/// Only observed device cells are indexed. No terrain is retained.
#[derive(Default)]
pub(crate) struct Terminals(BTreeMap<ChunkPos, BTreeMap<[u8; 3], BlockId>>);

impl Terminals {
    pub fn insert(&mut self, pos: BlockPos, block: BlockId) {
        let p = pos.local();
        self.0
            .entry(pos.chunk())
            .or_default()
            .insert([p.x, p.y, p.z], block);
    }

    pub fn remove(&mut self, pos: BlockPos) {
        if let Some(chunk) = self.0.get_mut(&pos.chunk()) {
            let p = pos.local();
            chunk.remove(&[p.x, p.y, p.z]);
            if chunk.is_empty() {
                self.0.remove(&pos.chunk());
            }
        }
    }

    fn in_chunk(&self, c: ChunkPos) -> impl Iterator<Item = (BlockPos, BlockId)> + '_ {
        self.0
            .get(&c)
            .into_iter()
            .flatten()
            .map(move |(&p, &block)| (c.origin().offset(p.map(i32::from)), block))
    }
}

impl Factory {
    /// 已经登记的机器和电力端子。读回纯地形区块也需核对先前设备是否还在。
    pub fn terminals_in(&self, c: ChunkPos) -> impl Iterator<Item = (BlockPos, BlockId)> + '_ {
        self.machines
            .observed
            .in_chunk(c)
            .chain(self.power.observed.in_chunk(c))
    }
}

// Sort only one group of live terminals at a time. Neither the cable map nor
// the holes left by retired machine and grid slots need a second copy.
fn by_attachment<S: Ord>(
    cells: impl Iterator<Item = (S, BlockPos)>,
) -> impl Iterator<Item = BlockPos> {
    std::iter::once_with(move || {
        let mut ordered: Vec<_> = cells.collect();
        ordered.sort_unstable();
        ordered.into_iter().map(|(_, pos)| pos)
    })
    .flatten()
}

/// 工场驻留格的职责。线缆、机器和电力端子各自拥有独立的接入顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidentKind {
    /// 生产机器。
    Machine,
    /// 发电机或储能设备。
    Power,
    /// 电缆。
    Cable,
}

impl Factory {
    /// 冷启动按机器接入顺序、发电机与电池共用的接入顺序、线缆坐标顺序重建。
    /// 只给出常驻位置，不含宿主的额外端子。实际方块由宿主从已提交区块读取。
    pub fn resident_cells(&self) -> impl Iterator<Item = (BlockPos, ResidentKind)> + '_ {
        let machines =
            by_attachment(self.machines.attachments()).map(|p| (p, ResidentKind::Machine));
        // A fluid generator is also a machine; the machine entry already names it.
        let power = by_attachment(self.power.attachments(self.plant.grid()))
            .filter(|p| self.machines.machine_at(*p).is_none())
            .map(|p| (p, ResidentKind::Power));
        machines
            .chain(power)
            .chain(self.cables.positions().map(|p| (p, ResidentKind::Cable)))
    }

    /// 已观测的光伏遮挡。最低位代表上方第一格，最高位代表第 64 格。
    pub fn panel_shade(&self, pos: BlockPos) -> Option<u64> {
        self.power.sky.mask(pos)
    }

    /// 在方块登记后恢复遮挡。当前位置没有光伏板时忽略旧值。
    pub fn restore_panel_shade(&mut self, pos: BlockPos, mask: u64) {
        self.power.sky.restore(pos, mask);
    }
}
