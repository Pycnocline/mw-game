//! 大型汽轮机进汽阀的会话入口：窗口读设定、写设定；大堆芯的厂房条件；厂房控制柜的启停。
//!
//! 设置文本的编码在 `mw_mod_factory::valve_item`，联机走 `Configure` 命令，单机直接调这里。

use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 池式大堆芯在不在合格的反应堆厂房里（不在就只能开到四分之一）；不是大堆芯为 `None`。
    pub fn reactor_shelter(&mut self, p: BlockPos) -> Option<bool> {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_ref()?
            .powerplants
            .shelter(p)
    }

    /// 汽轮机进汽阀的有效值、默认值与上限（毫升/秒）；没装叶轮或不是汽轮机为 `None`。
    pub fn turbine_valve(&mut self, p: BlockPos) -> Option<(u64, u64, u64)> {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_ref()?
            .powerplants
            .valve_range(p)
    }

    /// 设定汽轮机进汽阀（毫升/秒），超出叶轮上限的按上限；不是汽轮机返回 `false`。
    pub fn set_turbine_valve(&mut self, p: BlockPos, ml_s: u64) -> bool {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|m| m.factory.as_ref())
            .is_some_and(|f| f.powerplants.set_valve(p, ml_s))
    }

    /// `p` 处是不是港口调度台。
    pub fn is_dock(&self, p: BlockPos) -> bool {
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_some_and(|f| f.dock_view(p).is_some())
    }

    /// 设 `p` 处港口调度台的航线号，0 是不通航；那里不是调度台时返回 `false`。
    pub fn set_dock_route(&mut self, p: BlockPos, route: u16) -> bool {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|m| m.factory.as_mut())
            .is_some_and(|f| f.set_dock_route(p, route))
    }

    /// 开关厂房里 `p` 这台控制柜；那里不是时返回 `false`。
    pub fn set_plant_switch(&mut self, p: BlockPos, on: bool) -> bool {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|m| m.factory.as_mut())
            .is_some_and(|f| f.set_plant_switch(p, on))
    }
}
