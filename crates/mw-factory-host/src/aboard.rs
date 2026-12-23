//! 会动的方块格子（载具）上的机器和电网。
//!
//! 载具上的每一格都对应一个世界永远不会载入的远处坐标，由宿主给出。那里的机器和电缆归同一座
//! 工厂管，用同一个时钟、同一份存档和同一套窗口；工厂从世界里读不到这些方块，所以由宿主把
//! 方块变化直接交进来。只接机器和电网，管线与多方块结构不在内。

use crate::FactoryState;
use mw_machine::{Dropped, Haul};
use mw_world::{BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

/// 名字里带这些的不上车：多方块的控制器和接口，以及要看周围水面、天空、锅炉或玩家位置的。
const GROUNDED: [&str; 7] = [
    "_controller",
    "energy_port",
    "water_pump",
    "boiler",
    "steam_",
    "solar_",
    "charge_pad",
];

/// 名字里带这些的在别处记着自己的流体或设置，搬走就清空：热力设备、库网接口、管件和信号芯片等。
const OWN_BOOKS: [&str; 24] = [
    "boiler",
    "steam_superheater",
    "steam_valve",
    "fuel_cell_stack",
    "geothermal_well",
    "semifluid_generator",
    "decay_generator",
    "pump_unit",
    "turbine_unit",
    "pipe_filter",
    "pipe_limiter",
    "pipe_sorter",
    "inline_",
    "route_",
    "freq_chest",
    "vault_port_",
    "vault_term",
    "vault_tunnel_",
    "signal_chip",
    "threshold_switch",
    "sensor_stock",
    "grid_label",
    "info_screen",
    "camera_probe",
];

impl FactoryState {
    /// 这种方块在载具上能不能照常运转。
    pub fn rides(&self, blocks: &dyn BlockRegistry, block: BlockId) -> bool {
        let grounded = |name: &str| GROUNDED.iter().any(|part| name.contains(part));
        let shop = &self.industry.shop;
        let factory = &shop.factory;
        factory.can_haul(block)
            && blocks.def(block).is_some_and(|d| !grounded(&d.name))
            && !self.structures.is_controller(block)
            && (!factory.machines.is_machine(block)
                || shop.has_recipes(factory.machines.base(block)))
    }

    /// 地上 `pos` 这一格能不能跟着载具走：面上贴着推送件的要先拆下来。
    pub fn can_board(&self, blocks: &dyn BlockRegistry, pos: BlockPos, block: BlockId) -> bool {
        self.rides(blocks, block) && !self.industry.covers.has(pos)
    }

    /// 这种方块上车后，流体、电量或设置会不会清空，停车后要重新来。
    ///
    /// 机器、电力设备、线路开关和储罐都替它们留着；多方块的控制器和各类站点另有自己的账，
    /// 还不能跟着搬。
    pub fn loses(&self, blocks: &dyn BlockRegistry, block: BlockId) -> bool {
        let own = |name: &str| OWN_BOOKS.iter().any(|part| name.contains(part));
        let kept = self.industry.shop.factory.keeps_state(block) || self.tanks.is_tank_block(block);
        self.structures.is_controller(block)
            || !kept && blocks.def(block).is_some_and(|d| own(&d.name))
    }

    /// 把机器、电力设备和储罐里的内容搬到新位置停放，等那里的方块出现时认领。
    /// 那里的方块一直不报，内容就一直停放着，不推进，照常存档。
    ///
    /// 调用前要先让工厂看过世界里已有的方块变化。
    pub fn haul(&mut self, hauls: &[Haul]) {
        self.industry.shop.factory.haul(hauls);
        for h in hauls {
            self.tanks.haul(h.from, h.to);
        }
    }

    /// 停放着内容或设置的位置，地上正在用的储罐和开关也在里面，由宿主挑出车上的。
    pub fn stowed(&self) -> BTreeSet<BlockPos> {
        let mut out = self.industry.shop.factory.stowed();
        out.extend(self.tanks.positions());
        out
    }

    /// 这一格有没有搬家时要带走的内容或设置。
    pub fn holds(&self, pos: BlockPos) -> bool {
        self.industry.shop.factory.holds(pos) || self.tanks.holds(pos)
    }

    /// 停放在 `pos` 的方块没了：返回机器里掉出来的东西，电量、液体和设置一起清掉。
    pub fn discard(&mut self, pos: BlockPos) -> Option<Dropped> {
        self.tanks.discard(pos);
        self.industry.shop.factory.discard(pos)
    }

    /// 载具上的方块变化，坐标是宿主给的远处坐标。返回拆掉的机器里掉出来的东西。
    pub fn aboard_changed(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        self.industry.apply(world, events)
    }
}
