//! 巨型工厂厂房在工厂运行态里的接线：事件、退货与只读查询。

use mw_machine::Dropped;
use mw_mod_plant::HallView;
use mw_plant_line::Res;
use mw_world::{BlockPos, World, WorldEvent};

use crate::FactoryState;

impl FactoryState {
    /// 喂厂房事件（每刻都要调用，重检按游戏时间推进）。拆终端返回厂内实物。
    pub(crate) fn plant_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self
            .plant
            .on_events(&mut self.industry.shop.factory, world, events);
        gone.into_iter()
            .map(|(pos, stock)| {
                let mut out = Dropped {
                    pos,
                    items: Vec::new(),
                    fluids: Vec::new(),
                };
                for (res, n) in stock {
                    let n = u32::try_from(n).unwrap_or(u32::MAX);
                    match res {
                        Res::Item(item) => out.items.push((item, n)),
                        Res::Fluid(fluid) => out.fluids.push((fluid, n)),
                    }
                }
                out
            })
            .collect()
    }

    /// 某个厂房终端的状态。
    pub fn plant_view(&self, terminal: BlockPos) -> Option<HallView> {
        self.plant.site.view(terminal)
    }
}
