//! 发电站控制台：方块认出来，读数从发电设备站点取，单机与服务端共用。

use crate::FactoryState;
use mw_mod_powerplant::{PartView, StationView};
use mw_world::{BlockAccess, BlockPos, World};

impl FactoryState {
    /// `pos` 处是大型设备的部件时给出它的现状，单机与服务端共用。
    pub fn part_view(&self, world: &World, pos: BlockPos) -> Option<PartView> {
        self.powerplants.part_view(world, pos)
    }

    /// `pos` 处是控制台时给出它管得到的发电设备；是信息屏时只给屏上那一台；都不是为 `None`。
    /// `allowed` 回答这名玩家能不能碰那一座设备。
    pub fn station_view(
        &self,
        world: &World,
        pos: BlockPos,
        allowed: impl Fn([i32; 3]) -> bool,
    ) -> Option<StationView> {
        let block = world.block(pos)?;
        if self.powerplants.is_screen(block) {
            let view = self.powerplants.screen(pos, |p| allowed([p.x, p.y, p.z]));
            return Some(view);
        }
        self.powerplants
            .is_console(block)
            .then(|| self.powerplants.station(pos, |p| allowed([p.x, p.y, p.z])))
    }
}
