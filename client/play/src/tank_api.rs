//! 储罐窗口的会话入口：右键哪一格是储罐，以及单机读本机连柱得到的窗口内容。
//!
//! 窗口内容的编码与连柱规则在 `mw_factory_host::TankWindow`、`mw_mod_logistics::site::Tanks`，
//! 联机时由服务端回同一份内容（见 `network` 的窗口查询），这里不重复。

use crate::game::VoxelGame;
use mw_factory_host::TankWindow;
use mw_mod_logistics::site::Tanks;
use mw_world::BlockPos;

impl VoxelGame {
    /// 这一格是不是储罐方块。只看方块表和本机世界，联机时没有本机工厂线也能判断。
    pub fn is_tank_at(&self, p: BlockPos) -> bool {
        self.block(p)
            .is_some_and(|id| Tanks::new(self.registry()).is_tank_block(id))
    }

    /// 单机：`p` 所在储罐连柱的窗口内容；那里不是储罐或工厂包没启用为 `None`。
    pub fn tank_window_at(&self, p: BlockPos) -> Option<TankWindow> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        factory.tank_window_for(self.dim.streamer.world(), p, 0, |pos| {
            self.chests()
                .locks
                .allows(pos, crate::actions::LOCAL_PLAYER)
        })
    }
}

/// 液体登记键的显示：本地化名加完整 id，没有译名时只显示 id。与准星信息里的写法一致。
pub fn fluid_label(key: &str) -> String {
    match crate::look_factory::fluid_name(key) {
        Some(name) => crate::i18n::tr_args("play.fluid.named", &[("name", &name), ("key", key)]),
        None => format!("base:{key}"),
    }
}
