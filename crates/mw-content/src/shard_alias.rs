//! 分片物品与旧物品表重复时的别名表。
//!
//! 旧表早已有铁锭、铜板等物品，分片又以另一套命名给出同一件东西。玩家只应见到一个，
//! 所以以旧表键为准：分片键登记为旧键的别名，不再追加新物品；分片配方里的分片键
//! 改写为旧键，存档和其他配方按分片键查询时同样解析到旧物品。

/// `(分片键, 旧表键)`，按分片键排序。
pub const SHARD_ALIASES: &[(&str, &str)] = &[
    ("ingot_copper", "copper_ingot"),
    ("ingot_iron", "iron_ingot"),
    ("plate_copper", "copper_plate"),
    ("plate_iron", "iron_plate"),
    ("powder_copper", "copper_dust"),
    ("powder_iron", "iron_dust"),
    ("rod_copper", "copper_rod"),
    ("rod_iron", "iron_rod"),
    ("tube_iron", "iron_tube"),
    ("wire_copper", "wire"),
];

/// 分片键对应的旧表键；不是别名时原样返回。
pub fn canonical_key(key: &str) -> &str {
    SHARD_ALIASES
        .iter()
        .find(|(alias, _)| *alias == key)
        .map_or(key, |(_, target)| target)
}

/// 该键是否是分片里的重复物品。
pub fn is_alias(key: &str) -> bool {
    SHARD_ALIASES.iter().any(|(alias, _)| *alias == key)
}
