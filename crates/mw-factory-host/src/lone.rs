//! 单独放着的厂房设备、工序段和柜子：该放进哪座厂房，或该挨着哪台机器。
//!
//! 页面由 `mw_packs::lone_page` 摆，单机和服务端用同一份。

use crate::{plants, rigs, FactoryState};
use mw_world::BlockPos;

impl FactoryState {
    /// `pos` 放着 `block`（带 `base:`），它有自己的页面，却还没归进厂房，也没挨着用得上它的机器时，
    /// 返回能收它的厂房终端和机器的方块名，不带 `base:`。
    /// 柜子哪种机器都能用，名单为空；已经归了组的，以及有机器窗口的，返回 `None`。
    pub fn lone_piece(&self, pos: BlockPos, block: &str) -> Option<Vec<&'static str>> {
        let lone = self
            .plant_piece(pos)
            .is_none_or(|v| v.module.is_some() && v.stations == 0);
        let shop = &self.industry.shop;
        let window = shop.read_machine(pos, |_| ()).is_some() && !self.is_rig_module(pos);
        if !lone || window || !plants::is_plant_piece(block) {
            return None;
        }
        let name = block.strip_prefix("base:").unwrap_or(block);
        let name = name.split(':').next().unwrap_or(name);
        Some(
            plants::halls_for(name)
                .chain(rigs::hosts_of(name))
                .collect(),
        )
    }
}
