//! 箱子和抽屉柜的方块型号表：方块名、格数、每格容量。

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;
/// 箱子方块的名字和格数，由小到大。更大的型号用更好的材料做，格数止于设计里的上限。
pub(crate) const CHEST_KINDS: [(&str, usize); 27] = [
    ("base:chest", CHEST_SLOTS),
    // 漏斗的五个朝向。
    ("base:hopper", 5),
    ("base:hopper_east", 5),
    ("base:hopper_south", 5),
    ("base:hopper_west", 5),
    ("base:hopper_floor", 5),
    ("base:chest_copper", 36),
    ("base:chest_iron", 54),
    // 物流分片的三档箱（分片 logistics-misc-2）。
    ("base:chest_t1", 36),
    ("base:chest_t2", 54),
    ("base:chest_t3", 72),
    // 订单入库口：单档 72 格，存取和箱子一样（设计：logistics/content.md 第 12 节）。
    ("base:warehouse", 72),
    // 后期容器（分片 logistics-misc-later）：吸物箱、展示箱与防爆柜，格数取自规则模块常量。
    (
        "base:chest_vacuum",
        mw_logistics::logistics_misc_later::VACUUM_SLOTS,
    ),
    (
        "base:chest_display",
        mw_logistics::logistics_misc_later::DISPLAY_SLOTS,
    ),
    (
        "base:chest_blast",
        mw_logistics::logistics_misc_later::BLAST_CHEST_SLOTS,
    ),
    // 缓冲箱 t0 至 t3：格数是 64 件一组的组数（1、2、4、9），排出见 `buffers.rs`。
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

/// 抽屉柜方块的名字、格数与每格容量（分片 logistics-drawers 与 logistics-drawers-later）。
///
/// 抽屉柜就是每格容量独立于物品堆叠上限的箱子：管线、窗口、存档、拆毁掉落都走箱子的路径。
/// 加深件让每格多一份基础容量，最多三个，由后续步骤接入。
pub(crate) fn drawer_kinds() -> [(&'static str, usize, u32); 6] {
    use mw_logistics::logistics_drawers::base_capacity;
    use mw_logistics::logistics_drawers_later::slim_base_capacity;
    let std = |n| base_capacity(n).expect("标准柜格数");
    let slim = |n| slim_base_capacity(n).expect("薄型柜格数");
    [
        ("base:drawer_1", 1, std(1)),
        ("base:drawer_2", 2, std(2)),
        ("base:drawer_4", 4, std(4)),
        ("base:drawer_slim_2", 2, slim(2)),
        ("base:drawer_slim_4", 4, slim(4)),
        // 换算抽屉：一格，按小件计；服务端暂按普通抽屉存放，不做换算。
        ("base:drawer_convert", 1, 2_304),
    ]
}
