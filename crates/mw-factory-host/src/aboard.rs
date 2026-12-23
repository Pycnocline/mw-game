//! 会动的方块格子（载具）上的机器和电网。
//!
//! 载具上的每一格都对应一个世界永远不会载入的远处坐标，由宿主给出。那里的机器和电缆归同一座
//! 工厂管，用同一个时钟、同一份存档和同一套窗口；工厂从世界里读不到这些方块，所以由宿主把
//! 方块变化直接交进来。
//!
//! 管线、箱子和漏斗要看邻格，宿主同时把车上的方块写进世界的附页（`World::set_annex`），规则就和
//! 地面同一套。多方块结构、传输节点和调度网不在内。

use crate::FactoryState;
use mw_logistics::conduit::{Family, Part};
use mw_machine::{Dropped, Haul};
use mw_mod_logistics::site::{ChestAccess, Moves};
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

/// 名字里带这些的在别处记着自己的流体或设置，搬走就清空：热力设备、库网接口、直插件和信号芯片等。
const OWN_BOOKS: [&str; 22] = [
    "boiler",
    "steam_superheater",
    "steam_valve",
    "fuel_cell_stack",
    "geothermal_well",
    "semifluid_generator",
    "decay_generator",
    "pump_unit",
    "turbine_unit",
    "transfer_node",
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
        self.pipes_ride(block)
            || factory.can_haul(block)
                && blocks.def(block).is_some_and(|d| !grounded(&d.name))
                && !self.structures.is_controller(block)
                && (!factory.machines.is_machine(block)
                    || shop.has_recipes(factory.machines.base(block)))
    }

    /// 这种方块在载具上运转时要看邻格，宿主得写好附页才能让它上去。
    pub fn looks_around(&self, block: BlockId) -> bool {
        self.pipes_ride(block)
    }

    /// 管子、管边的驱动件和储罐。
    fn pipes_ride(&self, block: BlockId) -> bool {
        let pipes = self.conduits.blocks();
        let drive = |p: Part| !p.is_route() && p != Part::TransferNode;
        self.tanks.is_tank_block(block)
            || pipes.get(block).is_some_and(|(f, _)| f != Family::Cable)
            || pipes.part(block).is_some_and(drive)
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

    /// 把机器、电力设备、储罐和管子里的内容搬到新位置停放，等那里的方块出现时认领。
    /// 那里的方块一直不报，内容就一直停放着，不推进，照常存档。
    ///
    /// 调用前要先让工厂看过世界里已有的方块变化。同一次搬家要一起交进来，转的角度也相同：
    /// 管子和它两端的箱子、机器都在里面，管里的货才跟得上（见 [`Self::haul_spots`]）。
    pub fn haul(&mut self, hauls: &[Haul]) {
        let turn = hauls.first().map_or(0, |h| h.turn);
        let moves = Moves::new(hauls.iter().map(|h| (h.from, h.to)), turn);
        self.industry.haul_pipes(&moves, &mut self.conduits);
        self.industry.shop.factory.haul(hauls);
        for h in hauls {
            self.tanks.haul(h.from, h.to);
        }
    }

    /// 管线要跟着搬的位置：管子、驱动件和线两端的箱子与机器。
    pub fn haul_spots(&self) -> BTreeSet<BlockPos> {
        self.industry.pipe_spots()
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

    /// 载具上的方块变化，坐标是宿主给的远处坐标，`world` 的附页里已经是新的方块。
    /// 返回拆掉的机器和断开的管线里掉出来的东西。
    pub fn aboard_changed(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        chests: &mut impl ChestAccess,
    ) -> Vec<Dropped> {
        self.conduits.on_events(world, events);
        let mut out = self.tanks.on_events(world, events);
        out.extend(self.industry.apply(world, events));
        out.extend(self.industry.run_pipes_with_chests(
            world,
            &mut self.conduits,
            chests,
            &mut self.tanks,
            events,
        ));
        out
    }
}
