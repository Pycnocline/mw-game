//! 带宿主箱子的事件入口：单机把底座箱子经 `ChestAccess` 接进来。
//!
//! 与 [`FactoryState::on_events`] 的顺序一致，只是管线重建改走宿主箱子、流体改走储罐。
//! 推进见 [`FactoryState::advance_scheduled`]，单机与服务端共用。

use crate::site_stock::WithTrays;
use crate::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::ChestAccess;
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
        out.extend(self.apply_structures(world, device_events));
        self.pumped.apply(
            &mut self.industry.shop.factory,
            world,
            device_events,
            machine_events,
        );
        self.endgame
            .apply(&mut self.industry.shop.factory, world, device_events);
        self.drills
            .apply(&mut self.industry.shop.factory, world, device_events);
        self.hold_drills();
        self.compute.apply(world, device_events);
        self.drain_compute();
        self.drain_endgame();
        out.extend(self.plant_events(world, device_events));
        out.extend(self.seaport.apply(world, device_events));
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
}
