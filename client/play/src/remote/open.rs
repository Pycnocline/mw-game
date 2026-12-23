//! 联机右键：点在箱子、工作台或其他可使用的方块上，决定开哪一种窗口。
//!
//! 本机没有工厂状态，不知道哪些方块是机器。凡是可使用、又不是门、床、箱子、工作台的方块
//! 都登记为“可能的机器”，由宿主向服务端查询；服务端说那里没有机器就什么也不开。

use crate::VoxelGame;
use mw_player::UseAction;
use mw_world::{BlockPos, BlockRegistry};

/// 这一帧右键请求的窗口。
#[derive(Default)]
pub(crate) struct WindowAsk {
    /// 箱子。
    pub chest: Option<BlockPos>,
    /// 底座燃料熔炉。
    pub furnace: Option<BlockPos>,
    /// 三乘三合成台。
    pub bench: bool,
    /// 可能是机器，待服务端确认。
    pub opened: Option<BlockPos>,
    /// 储罐：待服务端回连柱内容。
    pub tank: Option<BlockPos>,
    /// 库网终端：待服务端回内容。
    pub vault: Option<BlockPos>,
}

impl WindowAsk {
    /// 这次右键没有要开的窗口。
    pub(crate) fn is_empty(&self) -> bool {
        [self.chest, self.furnace, self.opened, self.tank, self.vault]
            .iter()
            .all(Option::is_none)
            && !self.bench
    }
}

impl VoxelGame {
    /// 把这一帧的右键翻成窗口请求，写进 `out` 的 `chest`、`furnace`、`bench`、`opened`。门与床已在前面被拿走（见 `pick_remote_use`）。
    pub(crate) fn pick_remote_window(&self, action: Option<UseAction>) -> WindowAsk {
        let mut ask = WindowAsk::default();
        let Some(UseAction::Use(c)) = action else {
            return ask;
        };
        let at = BlockPos::new(c.x, c.y, c.z);
        let Some(id) = self.block(at) else {
            return ask;
        };
        if self
            .dim
            .simulation
            .state()
            .base
            .chests
            .is_chest(self.dim.streamer.world(), at)
            || self.is_disposal(at)
        {
            ask.chest = Some(at);
        } else if self
            .dim
            .simulation
            .state()
            .base
            .furnaces
            .is_furnace(self.dim.streamer.world(), at)
        {
            ask.furnace = Some(at);
        } else if self.registry.lookup("base:workbench") == Some(id) {
            ask.bench = true;
        } else if let Some(tank) = self.tank_here(at).then_some(at).or_else(|| self.gauge(at)) {
            ask.tank = Some(tank);
        } else if self.vault_here(id) {
            ask.vault = Some(at);
        } else if self.registry.is_usable(id) || self.site_here(id) {
            ask.opened = Some(at);
        }
        ask
    }
}

impl VoxelGame {
    /// 这种方块有没有站点页；工厂包没编进来时永远没有。
    pub(crate) fn site_here(&self, id: mw_world::BlockId) -> bool {
        #[cfg(feature = "factory")]
        {
            let def = self.registry.def(id);
            def.is_some_and(|d| {
                mw_packs::has_site_page(&d.name) || mw_factory_host::is_plant_piece(&d.name)
            })
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = id;
            false
        }
    }

    /// 这一格是不是储罐；工厂包没编进来时永远不是。
    fn vault_here(&self, id: mw_world::BlockId) -> bool {
        #[cfg(feature = "vault")]
        {
            self.online_terminal_at(id)
        }
        #[cfg(not(feature = "vault"))]
        {
            let _ = id;
            false
        }
    }

    /// 液位显示板读的储罐。
    fn gauge(&self, at: BlockPos) -> Option<BlockPos> {
        #[cfg(feature = "factory")]
        {
            self.gauge_target(at)
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = at;
            None
        }
    }

    pub(crate) fn tank_here(&self, at: BlockPos) -> bool {
        #[cfg(feature = "factory")]
        {
            self.is_tank_at(at)
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = at;
            false
        }
    }
}
