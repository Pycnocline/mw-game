//! 巨型工厂厂房在工厂运行态里的接线：事件、退货与只读查询。

use mw_machine::Dropped;
use mw_mod_plant::{HallView, PieceView, Stall};
use mw_plant_line::Res;
use mw_world::{BlockPos, World, WorldEvent};

use crate::plants::{terminal_block, REACTOR_HALL};
use crate::{FactoryState, HALL_PRINTS};

impl FactoryState {
    /// 喂厂房事件（每刻都要调用，重检按游戏时间推进）。拆终端返回厂内实物。
    pub(crate) fn plant_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self
            .plant
            .on_events(&mut self.industry.shop.factory, world, events);
        let halls = &self.plant.site;
        self.powerplants
            .update_shelter(|pos| halls.qualifies(pos, REACTOR_HALL));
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

    /// 某个厂房终端能用的图纸的稳定键。
    pub fn plant_prints(&self, terminal: BlockPos) -> Vec<&'static str> {
        let kind = self.plant.site.kind(terminal);
        let block = kind.and_then(terminal_block);
        let all = HALL_PRINTS.iter();
        all.filter(|p| Some(p.terminal_block) == block)
            .map(|p| p.id)
            .collect()
    }

    /// `pos` 所在的厂房终端；嵌套时取最里层，不在成形的厂房里为 `None`。
    /// 要求厂房条件的设备（发电、化工等）用它找到自己的厂房，再读 [`Self::plant_view`]。
    pub fn plant_at(&self, pos: BlockPos) -> Option<BlockPos> {
        self.plant.site.hall_at(pos)
    }

    /// 厂房里 `pos` 这台设备在不在干活；不是厂内设备为 `None`。画面用。
    pub fn plant_device_running(&self, pos: BlockPos) -> Option<bool> {
        self.plant.site.device_running(pos)
    }

    /// 厂房缺料或堵货停工时是哪种料：稳定键与是否流体。
    pub fn plant_short(&self, view: &HallView) -> Option<(String, bool)> {
        let (Stall::Input(res) | Stall::Output(res)) = view.stall? else {
            return None;
        };
        self.res_key(res)
    }

    /// `pos` 这个组件（厂房里的工位，或哪里的配套）的状态；不是为 `None`。
    pub fn plant_piece(&self, pos: BlockPos) -> Option<PieceView> {
        let hall = self.plant.site.piece_view(pos);
        // 柜子在厂房里却没带厂里的工位时，说它在厂房外那套里带了谁。
        let idle = hall.as_ref().is_none_or(|v| v.stations == 0);
        let own = idle.then(|| self.rig_piece(pos)).flatten();
        own.or(hall)
    }

    /// 开关 `pos` 这台控制柜；不是时返回 `false`。
    pub fn set_plant_switch(&mut self, pos: BlockPos, on: bool) -> bool {
        let factory = &mut self.industry.shop.factory;
        // 同一台柜子两套都可能认得，一起开关。
        let own = self.rigs.set_switch(factory, pos, on);
        self.hold_drills();
        self.plant.site.set_switch(pos, on) || own
    }

    /// 物品编号的稳定键；没有这种物品为 `None`。
    pub fn item_key(&self, id: u32) -> Option<String> {
        let items = self.industry.items();
        let known = (id as usize) < items.len();
        known.then(|| items.get(mw_items::ItemId(id)).key.clone())
    }

    /// 物料的稳定键与是否流体。
    pub fn res_key(&self, res: Res) -> Option<(String, bool)> {
        match res {
            Res::Item(id) => Some((self.item_key(id)?, false)),
            Res::Fluid(id) => Some((self.industry.fluid_key(id)?.to_owned(), true)),
        }
    }
}
