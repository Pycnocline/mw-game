//! 箱子与抽屉柜的方块型号表：方块名、格数、每格容量。

use mw_world::{BlockId, BlockRegistry};

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;

/// 箱子方块名与格数。`base:warehouse` 仅在工厂包登记了该方块时才会生效。
pub(crate) const CHEST_KINDS: [(&str, usize); 29] = [
    ("base:crafter", 10),
    ("base:chest", CHEST_SLOTS),
    ("base:work_depot", CHEST_SLOTS),
    ("base:hopper", 5),
    ("base:hopper_east", 5),
    ("base:hopper_south", 5),
    ("base:hopper_west", 5),
    ("base:hopper_floor", 5),
    ("base:chest_copper", 36),
    ("base:chest_iron", 54),
    // 物流分片的三档箱：36、54、72 格（分片 logistics-misc-2）。
    ("base:chest_t1", 36),
    ("base:chest_t2", 54),
    ("base:chest_t3", 72),
    ("base:warehouse", 72),
    // 后期容器：展示箱 24 格、防爆柜 54 格（分片 logistics-misc-later）。
    ("base:chest_display", 24),
    ("base:chest_blast", 54),
    ("base:chest_vacuum", CHEST_SLOTS),
    // 缓冲箱 t0 至 t3：格数是 64 件一组的组数，排出由工厂线的缓冲箱宿主负责。
    ("base:buffer_chest_t0", 1),
    ("base:buffer_chest_t1", 2),
    ("base:buffer_chest_t2", 4),
    ("base:buffer_chest_t3", 9),
    // 载具和站台的对接口，四个朝向。
    ("base:dock_out", 9),
    ("base:dock_out:east", 9),
    ("base:dock_out:south", 9),
    ("base:dock_out:west", 9),
    ("base:dock_in", 9),
    ("base:dock_in:east", 9),
    ("base:dock_in:south", 9),
    ("base:dock_in:west", 9),
];

/// 抽屉柜方块名、格数与每格容量（分片 logistics-drawers 与 logistics-drawers-later）。
/// 每格容量独立于物品堆叠上限，其余行为与箱子相同。
pub(crate) const DRAWER_KINDS: [(&str, usize, u32); 6] = [
    ("base:drawer_1", 1, 2_048),
    ("base:drawer_2", 2, 1_024),
    ("base:drawer_4", 4, 512),
    ("base:drawer_slim_2", 2, 512),
    ("base:drawer_slim_4", 4, 256),
    // 换算抽屉：一格，按小件计（256 个大件）。
    ("base:drawer_convert", 1, 2_304),
];

/// 本局方块表里已登记的型号：方块、格数、每格容量覆盖值（箱子为 `None`）。
pub(crate) fn resolve(registry: &dyn BlockRegistry) -> Vec<(BlockId, usize, Option<u32>)> {
    CHEST_KINDS
        .iter()
        .map(|&(name, n)| (name, n, None))
        .chain(DRAWER_KINDS.iter().map(|&(name, n, c)| (name, n, Some(c))))
        .filter_map(|(name, n, cap)| registry.lookup(name).map(|b| (b, n, cap)))
        .collect()
}
