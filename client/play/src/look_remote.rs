//! 联机准星：本机没有容器和机器的状态，记下在看哪一格，由连接那边向服务端问，回来的内容
//! 供信息卡用，不开窗。

use crate::game::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 准星问到了哪一步。
#[derive(Default)]
pub(crate) struct Looked {
    /// 上一帧指着、想知道里面有什么的箱子或熔炉。
    pub(crate) chest: Option<BlockPos>,
    /// 上一帧指着的机器或储罐。
    #[cfg(feature = "factory")]
    machine: Option<BlockPos>,
    /// 最近一次问回来的机器或储罐内容。
    #[cfg(feature = "factory")]
    pub(crate) content: Option<(BlockPos, Content)>,
}

/// 问回来的窗口内容。
#[cfg(feature = "factory")]
pub(crate) enum Content {
    Machine(Box<mw_factory_host::MachineWindow>),
    Tank(mw_factory_host::TankWindow),
    Storage(mw_factory_host::StorageCard),
}

impl VoxelGame {
    /// 联机时记下这一格要问什么；单机什么也不做。
    pub(crate) fn want_looked(&mut self, pos: BlockPos, block: BlockId) {
        if self.remote_life.is_none() {
            return;
        }
        let kind = self.window_block(pos).unwrap_or(block);
        let furnaces = &self.dim.simulation.state().base.furnaces;
        let boxed = self.chests().size_of(kind).is_some()
            || furnaces.is_furnace(self.dim.streamer.world(), pos);
        #[cfg(feature = "factory")]
        let machine = !boxed
            && (self.registry.is_usable(block) || self.site_here(block) || self.tank_here(pos));
        if let Some(life) = self.remote_life.as_mut() {
            life.looked.chest = boxed.then_some(pos);
            #[cfg(feature = "factory")]
            {
                life.looked.machine = machine.then_some(pos);
            }
        }
    }

    /// 装下服务端回的箱子或熔炉内容；解不开就保持原样。
    pub fn install_looked_box(&mut self, pos: BlockPos, data: &[u8]) {
        let furnaces = &self.dim.simulation.state().base.furnaces;
        let _ = if furnaces.is_furnace(self.dim.streamer.world(), pos) {
            self.install_remote_furnace(pos, data)
        } else {
            self.install_remote_chest(pos, data)
        };
    }

    /// 取走上一帧准星指着的箱子或熔炉。
    pub fn take_looked_chest(&mut self) -> Option<BlockPos> {
        self.remote_life.as_mut()?.looked.chest.take()
    }
}

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 取走上一帧准星指着的机器或储罐。
    pub fn take_looked_machine(&mut self) -> Option<BlockPos> {
        self.remote_life.as_mut()?.looked.machine.take()
    }

    /// 装下服务端回的 `pos` 处窗口内容；不是机器也不是储罐就清掉。
    pub fn install_looked_machine(&mut self, pos: BlockPos, data: Option<&[u8]>) {
        use mw_factory_host::{MachineWindow, PipeWindow, StorageCard, TankWindow};
        let inner = data.map(|d| PipeWindow::split_covers(d).map_or(d, |(_, inner)| inner));
        let content = inner.and_then(|d| {
            if TankWindow::is_tank(d) {
                return TankWindow::decode(d).ok().map(Content::Tank);
            }
            if StorageCard::is_storage(d) {
                return StorageCard::decode(d).ok().map(Content::Storage);
            }
            let machine = MachineWindow::decode(d).ok()?;
            Some(Content::Machine(Box::new(machine)))
        });
        if let Some(life) = self.remote_life.as_mut() {
            life.looked.content = content.map(|c| (pos, c));
        }
    }

    /// 联机时问回来的 `pos` 处内容。
    pub(crate) fn looked_content(&self, pos: BlockPos) -> Option<&Content> {
        let (at, content) = self.remote_life.as_ref()?.looked.content.as_ref()?;
        (*at == pos).then_some(content)
    }
}

/// 这段查询回复是不是储能柜内容（只供信息卡，不开窗）。
#[cfg(feature = "factory")]
pub fn is_storage_card(data: &[u8]) -> bool {
    mw_factory_host::StorageCard::is_storage(data)
}
