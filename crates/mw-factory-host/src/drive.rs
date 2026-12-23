//! 宿主每刻驱动工厂的两步：先喂世界事件，再按游戏时间推进。
//!
//! 顺序与单机阶段钩子一致：管线标签与储罐、机器入账、结构成形、热力站点、管线重建，最后推进时钟。
//! 箱子适配留给宿主；本入口只用物流自己的容器表，宿主没有箱子时也能跑。

use crate::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::Containers;
use mw_runtime::SimPool;
use mw_world::{BlockId, BlockPos, World, WorldEvent};

impl FactoryState {
    /// 处理这一刻累积的世界事件，返回退不回去的物品与流体（拆机、管线在途货物、储罐溢出）。
    pub fn on_events(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.vacuum.on_events(world, events, self.industry.now_ms());
        self.remove_frequency_entries(events);
        self.conduits.on_events(world, events);
        let mut out = self.tanks.on_events(world, events);
        out.extend(self.industry.apply(world, events));
        self.outage
            .apply(&self.industry.shop.factory, world, events);
        self.meter_log.apply(&self.industry.shop.factory, events);
        self.structures.apply(world, events);
        self.alarms.apply(world, events);
        if let Some(sites) = &mut self.sites {
            sites.apply(world, events);
            out.extend(sites.take_spilled());
        }
        out.extend(self.apply_structures(world, events));
        self.pumped
            .apply(&mut self.industry.shop.factory, world, events, events);
        self.endgame
            .apply(&mut self.industry.shop.factory, world, events);
        self.drills
            .apply(&mut self.industry.shop.factory, world, events);
        self.compute.apply(world, events);
        self.drain_compute();
        self.drain_endgame();
        out.extend(self.plant_events(world, events));
        out.extend(self.seaport.apply(world, events));
        out.extend(
            self.industry
                .run_pipes(world, &mut self.conduits, containers, events),
        );
        out
    }

    /// 把结构识别结果交给炉、发电设备与储能，返回炉子退出的货物。单机与服务端入口共用。
    pub(crate) fn apply_structures(
        &mut self,
        world: &World,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.wire_structures(world, events);
        self.thermal.take_dropped()
    }

    /// 同 [`Self::apply_structures`]，退出的货物留到下一次再取。
    pub(crate) fn wire_structures(&mut self, world: &World, events: &[WorldEvent]) {
        let structures = &self.structures;
        // 没载入的格子按最后的样子读，设备不会因为一部分区块流出而重算。
        let seen = &structures.view(world);
        let formed = |pos| structures.formed_info(pos);
        let factory = &mut self.industry.shop.factory;
        self.thermal.apply_formed(factory, seen, events, formed);
        self.powerplants.apply(factory, seen, events, formed);
        self.powerplants.relink(factory);
        self.storage.apply(factory, seen, events, formed);
        self.vault_towers.apply(factory, seen, events, formed);
        self.resolvers.apply(factory, seen, events, formed);
        self.resolvers.relink(factory);
        self.catalyst_forges.apply(factory, seen, events, formed);
        self.catalyst_forges.relink(factory);
        self.star_forges
            .apply(factory, seen, events, structures.controllers(), |pos| {
                structures.formed_facing(pos)
            });
        self.star_forges.relink(factory);
        self.press_lines.apply(factory, world, events);
        self.rigs.apply(factory, world, events);
        self.bulk_furnaces
            .apply(factory, seen, events, structures.controllers(), |pos| {
                structures.formed(pos)
            });
    }

    /// 对照测试与排查用：下一次处理时面件全部重接、报警器全部重查。结果应当与增量处理一致。
    pub fn invalidate_signal_caches(&mut self) {
        self.industry.covers.invalidate();
        self.alarms.recheck_all();
    }

    /// 取走设备部件该换的外观（成形待机、运转、不成形换回本名），由宿主写进世界。
    ///
    /// 工厂不改世界，只说“哪一格该是哪个方块”；宿主写完后产生的方块事件下一刻照常喂回 [`Self::on_events`]。
    /// 单机每刻在推进之后调用并写入；联机服务端的写入路径另行接。
    pub fn take_block_edits(&mut self, world: &World) -> Vec<(BlockPos, BlockId)> {
        let now = self.industry.now_ms();
        let mut edits = self.powerplants.take_appearance_edits(world, now);
        let structures = &self.structures;
        edits.extend(
            self.thermal
                .take_appearance_edits(world, now, |pos| structures.formed_info(pos)),
        );
        edits.extend(self.camera_block_edits(world));
        edits.extend(self.industry.dig_quarries(world));
        let changed = self.industry.covers.take_signal_changes();
        self.alarms.signals_changed(changed);
        edits.extend(self.alarms.edits(world, &self.industry));
        if let Some(sites) = &mut self.sites {
            edits.extend(sites.run_world(world));
        }
        edits
    }

    /// 按游戏时间推进工厂 `dt_ms` 毫秒：电网结算、机器生产、冷却架与井口。
    pub fn advance(&mut self, dt_ms: u64) -> Result<(), String> {
        self.advance_scheduled(dt_ms, None, |_| {})
    }

    /// 同 [`FactoryState::advance`]，机器推进可用宿主给的线程池，`phase` 记录子阶段耗时。
    ///
    /// 单机与服务端都走这里，供电规则、探头用电和站点顺序因此一致。
    pub fn advance_scheduled(
        &mut self,
        dt_ms: u64,
        pool: Option<&SimPool>,
        mut phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), String> {
        self.sliced(dt_ms, |state, ms| state.step(ms, pool, &mut phase))
    }

    fn step(
        &mut self,
        dt_ms: u64,
        pool: Option<&SimPool>,
        phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), String> {
        self.thermal.relink(&self.industry.shop.factory);
        self.powerplants.relink(&self.industry.shop.factory);
        self.resolvers.relink(&self.industry.shop.factory);
        self.catalyst_forges.relink(&self.industry.shop.factory);
        let target = self.industry.now_ms().saturating_add(dt_ms);
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(target);
        }
        self.sync_camera_loads();
        self.sync_site_loads();
        self.industry.shop.factory.link_motors();
        self.seaport.sync_loads(&mut self.industry.shop.factory);
        let before = self.industry.now_ms();
        self.industry.advance_shop_scheduled(dt_ms, pool, phase)?;
        self.plant.advance(dt_ms);
        self.seaport.advance(&mut self.industry, dt_ms);
        self.drain_compute();
        self.drain_endgame();
        if let Some(sites) = &mut self.sites {
            sites.advance(dt_ms)?;
            sites.pump_supplies()?;
            sites.pump_hands()?;
            sites.collect(self.industry.shop.items());
        }
        self.pump_site_fluids()?;
        self.apply_camera_power(before)?;
        self.apply_site_power()?;
        self.thermal.step_racks(target);
        Ok(())
    }
}
