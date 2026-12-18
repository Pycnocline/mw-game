//! 物流接线模块的只读诊断模型与跨线程快照类型。

use mw_logistics::{FluidId, ItemId};
use mw_world::BlockPos;

/// 单个箱子的只读状态摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestDiag {
    /// 箱子方块坐标。
    pub pos: BlockPos,
    /// 总格数。
    pub slots: usize,
    /// 当前存放物品总数。
    pub total: u32,
    /// 原始格序，保留空格，便于按指定物品计算余量。
    pub contents: Vec<Option<ItemCount>>,
    /// 每格堆叠上限。
    pub limit: u32,
}

/// 单个储罐的只读状态摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TankDiag {
    /// 储罐方块坐标。
    pub pos: BlockPos,
    /// 储罐总容量，单位毫升。
    pub capacity: u32,
    /// 当前存储流体种类与体积，单位毫升。
    pub contents: Option<(FluidId, u32)>,
}

/// 物流与管网系统的只读跨线程快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogisticsSnapshot {
    /// 已推进的游戏毫秒。
    pub now_ms: u64,
    /// 箱子总数。
    pub chest_count: usize,
    /// 储罐总数。
    pub tank_count: usize,
    /// 物品管线总数。
    pub item_link_count: usize,
    /// 已建立的有向物品线。
    pub lines: Vec<LineView>,
    /// 流体管线总数。
    pub fluid_link_count: usize,
    /// 所有箱子内静止物品总数。
    pub items_stored: u64,
    /// 所有物品管线在途物品总数。
    pub items_in_transit: u64,
    /// 所有储罐内静止液体总量，单位毫升。
    pub fluid_stored_ml: u64,
    /// 所有流体管线在途液体总量，单位毫升。
    pub fluid_in_transit_ml: u64,
    /// 已设置标签的管道格数。
    pub tag_count: usize,
    /// 所有箱子列表，按坐标升序排列。
    pub chests: Vec<ChestDiag>,
    /// 所有储罐列表，按坐标升序排列。
    pub tanks: Vec<TankDiag>,
}

/// 用于查询箱中指定物品数量的简单辅助筛选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemCount {
    /// 物品编号。
    pub item: ItemId,
    /// 数量。
    pub count: u32,
}

/// 从实际运输线读取的首段入场条件和全程服务时间。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineView {
    /// 起点箱。
    pub from: BlockPos,
    /// 终点箱。
    pub to: BlockPos,
    /// 不含排队的通过时间。
    pub ms: u32,
    /// 首段目前还能接受的包量。
    pub room: u32,
    /// 允许的物品，空表表示不限。
    pub whitelist: Vec<ItemId>,
}
impl ChestDiag {
    /// 给定物品现有数量和可再放入的数量。异种占格不计入空位。
    pub fn count_room(&self, item: ItemId) -> (u32, u32) {
        let (mut count, mut room) = (0, 0);
        for slot in &self.contents {
            match slot {
                Some(s) if s.item == item => {
                    count += s.count;
                    room += self.limit - s.count;
                }
                None => room += self.limit,
                _ => {}
            }
        }
        (count, room)
    }
}

/// 到期运输触发的刷新通知，不分配或转移库存。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreightChanged {
    /// 物流结算的游戏毫秒。
    pub at_ms: u64,
}
