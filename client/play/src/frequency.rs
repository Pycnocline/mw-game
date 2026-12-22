//! 单机与远端公用的手持入口。联机只把目标交给宿主，不预测扣费和货物。
use crate::{actions::LOCAL_PLAYER, Survival, VoxelGame};
pub use mw_factory_host::frequency::FrequencyWindow;
use mw_factory_host::frequency::{held_pouch, HAND};
use mw_items::{ItemRegistry, ItemStack};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 手持同频袋专用窗口地址。
pub const POUCH: BlockPos = BlockPos::new(HAND[0], HAND[1], HAND[2]);

impl VoxelGame {
    pub(crate) fn factory_window_target(&self, p: BlockPos) -> Option<BlockPos> {
        self.dim
            .simulation
            .state()
            .factory
            .as_ref()
            .filter(|f| {
                f.industry.is_machine(p)
                    || f.industry.is_generator(p)
                    || f.industry.is_meter(p)
                    || f.industry.storage_status(p).is_some()
                    || f.is_outage_recorder(p)
                    || f.pumped_at(p).is_some()
                    || self.is_frequency_chest(p)
            })
            .map(|_| p)
            // 联机局的本地工厂不一定认得蓄能站，按方块名放行，内容向服务端查。
            .or_else(|| self.is_pumped_controller(p).then_some(p))
            // 没搭完的多方块控制器：开缺料清单。
            .or_else(|| self.structure_plan(p).map(|_| p))
    }

    /// 方块判断不依赖本地工厂，远端局也可使用。
    pub fn is_frequency_chest(&self, p: BlockPos) -> bool {
        self.registry()
            .lookup("base:freq_chest")
            .is_some_and(|id| self.block(p) == Some(id))
    }

    fn is_pumped_controller(&self, p: BlockPos) -> bool {
        self.registry()
            .lookup("base:pumped_station_controller_t2")
            .is_some_and(|id| self.block(p) == Some(id))
    }

    /// 读取单机玩家当前手持入口或实体箱的窗口快照。
    pub fn frequency_window(
        &self,
        p: BlockPos,
        items: &ItemRegistry,
        held: Option<ItemStack>,
    ) -> Option<FrequencyWindow> {
        if p != POUCH && !self.is_frequency_chest(p) {
            return None;
        }
        let sim = &self.dim.simulation;
        let hand = held.and_then(|s| held_pouch(items, s));
        sim.state().factory.as_ref()?.frequency_window(
            LOCAL_PLAYER,
            sim.now_ms(),
            [p.x, p.y, p.z],
            hand,
        )
    }
}

/// 手持物优先使用，避免同时触发放置、副手或被瞄准方块。
pub(crate) fn use_pouch(input: &mut FrameInput, s: Option<&Survival<'_>>) -> bool {
    if !(input.use_pressed || input.use_held) {
        return false;
    }
    if s.is_some_and(|s| {
        s.inv
            .held()
            .is_some_and(|h| s.items.get(h.item).key == "freq_pouch")
    }) {
        input.use_held = false;
        return std::mem::take(&mut input.use_pressed);
    }
    false
}

impl crate::production::PlayState {
    pub(crate) fn remove_frequency_entries(&mut self, events: &[mw_world::WorldEvent]) {
        if let Some(f) = &mut self.factory {
            f.remove_frequency_entries(events);
        }
    }
}

/// 箱子被挖掉或换成别的方块后，清掉它在同频入口名单里的登记。
pub(crate) fn forget_entries(simulation: &mut crate::host::Host, events: &[mw_world::WorldEvent]) {
    if let Some(state) = simulation.edit(mw_mod_machine::MACHINE_ID) {
        state.remove_frequency_entries(events);
    }
}
