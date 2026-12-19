//! 底座通用的世界掉落载荷与安全物品表查询，不依赖任何玩法包类型。

use mw_items::{ItemDef, ItemId, ItemRegistry};
use mw_world::BlockPos;

/// 方块、容器或可选玩法包设备被拆毁或溢出时交回底座处理的物品与流体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// 掉落发生的世界方块坐标。
    pub pos: BlockPos,
    /// 要落地的物品 `(ItemId, count)` 列表。
    pub items: Vec<(u32, u32)>,
    /// 无法放进背包、保留给流体处理方的流体 `(FluidId, ml)` 列表。
    pub fluids: Vec<(u32, u32)>,
}

/// 按编号安全读取物品定义；存档里残留的未知编号返回 `None` 而不是 panic。
pub(crate) fn item_def(items: &ItemRegistry, id: u32) -> Option<&ItemDef> {
    ((id as usize) < items.len()).then(|| items.get(ItemId(id)))
}

/// 按编号安全读取堆叠上限；未知编号退回 `64`。
pub(crate) fn max_stack_or(items: &ItemRegistry, id: u32) -> u32 {
    if (id as usize) < items.len() {
        items.max_stack(ItemId(id))
    } else {
        64
    }
}
