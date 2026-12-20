//! 发电机与储能柜的只读状态：准星行和测试共用，写入仍走各自的入口。

use crate::industry::Industry;
use mw_machine::{GeneratorView, StorageView};
use mw_world::BlockPos;

impl Industry {
    /// 终端位置上的发电机状态；不是发电机返回 `None`。
    pub fn generator_status(&self, pos: BlockPos) -> Option<GeneratorView> {
        let f = &self.shop.factory;
        f.power.generator_view(f.plant.grid(), f.plant.flows(), pos)
    }

    /// 终端位置上的储能柜状态；不是储能柜返回 `None`。
    pub fn storage_status(&self, pos: BlockPos) -> Option<StorageView> {
        let f = &self.shop.factory;
        f.power.storage_view(f.plant.grid(), f.plant.flows(), pos)
    }
}
