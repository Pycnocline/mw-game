//! 带宿主箱子与并行预算的驱动入口：单机把底座箱子经 `ChestAccess` 接进来，并在线程池里推进。
//!
//! 与 [`FactoryState::on_events`]、[`FactoryState::advance`] 的顺序一致，只是管线重建改走宿主箱子、
//! 流体改走储罐，推进改用宿主给的线程池。

use crate::site_stock::WithTrays;
use crate::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::ChestAccess;
use mw_runtime::SimPool;
use mw_world::{World, WorldEvent};

impl FactoryState {
    /// 同 [`FactoryState::on_events`]，物品管线经宿主箱子重建。
    ///
    /// `device_events` 供管线标签、储罐、结构、热力与管线使用（宿主可先滤掉纯地形区块加载）；
    /// `machine_events` 供机器与电网使用，须是完整事件，纯石头屋顶和清空的线路区块也会改变供电；
    /// 结构也从中记下被滤掉的地形区块，留到下次重查时一并看。
    pub fn on_events_with_chests(
        &mut self,
        world: &World,
        device_events: &[WorldEvent],
        machine_events: &[WorldEvent],
        chests: &mut impl ChestAccess,
    ) -> Vec<Dropped> {
        self.vacuum
            .track(world, device_events, self.industry.now_ms(), |pos| {
                chests.vacuum_chest(world, pos)
            });
        self.remove_frequency_entries(device_events);
        self.conduits.on_events(world, device_events);
        let mut out = self.tanks.on_events(world, device_events);
        out.extend(self.industry.apply(world, machine_events));
        self.outage
            .apply(&self.industry.shop.factory, world, machine_events);
        self.meter_log
            .apply(&self.industry.shop.factory, machine_events);
        self.structures
            .apply_filtered(world, device_events, machine_events);
        self.alarms.apply(world, device_events);
        if let Some(sites) = &mut self.sites {
            sites.apply(world, device_events);
            out.extend(sites.take_spilled());
        }
        let structures = &self.structures;
        self.thermal.apply_formed(
            &mut self.industry.shop.factory,
            world,
            device_events,
            |pos| structures.formed_info(pos),
        );
        out.extend(self.thermal.take_dropped());
        self.powerplants.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            |pos| structures.formed_info(pos),
        );
        self.powerplants.relink(&self.industry.shop.factory);
        self.storage.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            |pos| structures.formed_info(pos),
        );
        self.pumped.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            machine_events,
        );
        self.vault_towers.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            |pos| structures.formed_info(pos),
        );
        self.endgame
            .apply(&mut self.industry.shop.factory, world, device_events);
        self.resolvers.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            |pos| structures.formed_info(pos),
        );
        self.resolvers.relink(&self.industry.shop.factory);
        self.compute.apply(world, device_events);
        self.drain_compute();
        self.drain_endgame();
        out.extend(self.plant_events(world, device_events));
        let mut chests = WithTrays {
            chests,
            sites: self.sites.as_mut(),
        };
        out.extend(self.industry.run_pipes_with_chests(
            world,
            &mut self.conduits,
            &mut chests,
            &mut self.tanks,
            device_events,
        ));
        out
    }

    /// 同 [`FactoryState::advance`]，在宿主预算内按阶段并行推进，`phase` 记录子阶段耗时。
    pub fn advance_scheduled(
        &mut self,
        dt_ms: u64,
        pool: Option<&SimPool>,
        mut phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), String> {
        self.sliced(dt_ms, |state, ms| {
            state.step_scheduled(ms, pool, &mut phase)
        })
    }

    fn step_scheduled(
        &mut self,
        dt_ms: u64,
        pool: Option<&SimPool>,
        phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), String> {
        self.thermal.relink(&self.industry.shop.factory);
        self.powerplants.relink(&self.industry.shop.factory);
        self.resolvers.relink(&self.industry.shop.factory);
        let target = self.industry.now_ms().saturating_add(dt_ms);
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(target);
        }
        self.industry
            .shop
            .advance_scheduled(dt_ms, pool, phase)
            .map_err(str::to_string)?;
        self.plant.advance(dt_ms);
        self.drain_compute();
        self.drain_endgame();
        self.thermal.step_racks(target);
        if let Some(sites) = &mut self.sites {
            sites.advance(dt_ms)?;
            sites.collect(self.industry.shop.items());
        }
        Ok(())
    }
}
