//! 玩法包（畜牧包、农耕包）已经登记、同时又写在生物类分片里的物品与方块键。
//!
//! 这 7 个键由玩法包追加到物品表（`mw-mod-husbandry` 的 `milk`、`egg`、`fodder`、`trough`、`pen_fence`，
//! `mw-mod-farm` 的 `seed_wheat`、`produce_wheat`）。`mw-content` 不能依赖玩法包，所以这里硬编码；
//! 默认物品表不经过玩法包，两条装配路径都要跳过它们，避免同一标识被登记两次。
//! 其中 `trough` 与 `pen_fence` 是方块条目，同样不进入物流方块表，也不接放置物品。
//! 引用这些键的分片配方视为“引用了未登记物品”，计入跳过报告。
//! 本表由 `tests/shard_pack_owned.rs` 核对：每个键在分片里确有条目，且不进入物品与方块表。

/// 归属玩法包的分片键（不含 `base:` 前缀）。
pub const PACK_OWNED: [&str; 7] = [
    "milk",
    "egg",
    "fodder",
    "trough",
    "pen_fence",
    "seed_wheat",
    "produce_wheat",
];

/// 该键是否归属玩法包、应由分片装配跳过。
pub fn is_pack_owned(key: &str) -> bool {
    PACK_OWNED.contains(&key)
}
