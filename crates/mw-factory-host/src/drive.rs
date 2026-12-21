//! 宿主每刻驱动工厂的两步：先喂世界事件，再按游戏时间推进。
//!
//! 顺序与单机阶段钩子一致：管线标签与储罐、机器入账、结构成形、热力站点、管线重建，最后推进时钟。
//! 箱子适配留给宿主；本入口只用物流自己的容器表，宿主没有箱子时也能跑。

use crate::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::Containers;
use mw_world::{World, WorldEvent};

impl FactoryState {
    /// 处理这一刻累积的世界事件，返回退不回去的物品与流体（拆机、管线在途货物、储罐溢出）。
    pub fn on_events(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.conduits.on_events(world, events);
        let mut out = self.tanks.on_events(world, events);
        out.extend(self.industry.apply(world, events));
        self.structures.apply(world, events);
        let structures = &self.structures;
        self.thermal
            .apply_formed(&mut self.industry.shop.factory, world, events, |pos| {
                structures.formed_info(pos)
            });
        out.extend(self.thermal.take_dropped());
        self.powerplants
            .apply(&mut self.industry.shop.factory, world, events, |pos| {
                structures.formed_info(pos)
            });
        self.powerplants.relink(&self.industry.shop.factory);
        self.storage
            .apply(&mut self.industry.shop.factory, world, events, |pos| {
                structures.formed_info(pos)
            });
        out.extend(
            self.industry
                .run_pipes(world, &mut self.conduits, containers, events),
        );
        out
    }

    /// 按游戏时间推进工厂 `dt_ms` 毫秒：电网结算、机器生产、冷却架与井口。
    pub fn advance(&mut self, dt_ms: u64) -> Result<(), String> {
        self.thermal.relink(&self.industry.shop.factory);
        self.powerplants.relink(&self.industry.shop.factory);
        let target = self.industry.now_ms().saturating_add(dt_ms);
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(target);
        }
        self.industry.shop.advance(dt_ms)?;
        self.thermal.step_racks(target);
        Ok(())
    }
}
