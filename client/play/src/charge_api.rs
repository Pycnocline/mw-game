//! 储能阵列充电来源的会话入口。
//!
//! 设置文本的编码在 `mw_mod_factory::charge_item`，联机走 `Configure` 命令，单机直接调这里。

use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 设定储能阵列的充电来源：`any` 为真时燃料发电机也为充电运行，否则只收富余的免费能量。
    /// `p` 是阵列控制器；不是成形的阵列返回 `false`。
    pub fn set_array_charge(&mut self, p: BlockPos, any: bool) -> bool {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .and_then(|m| m.factory.as_mut())
            .is_some_and(|f| {
                let factory = &mut f.industry.shop.factory;
                f.storage.set_charge_from_any(factory, p, any)
            })
    }
}
