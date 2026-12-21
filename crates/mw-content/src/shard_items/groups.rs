//! 分片装配用的内置分组表：固定顺序为 industry、power、logistics、world，组内按目录名升序；`industry-circuits` 是例外，排在最后。

/// 一个内置分片分组：目录名与随包嵌入的 `shard.json` 文本。
pub struct ShardGroup {
    /// 分组目录名，与分片 `group` 字段一致。
    pub name: &'static str,
    /// 分片 JSON 文本。
    pub json: &'static str,
}

macro_rules! group {
    ($name:literal) => {
        ShardGroup {
            name: $name,
            json: include_str!(concat!("../../data/shards/", $name, "/shard.json")),
        }
    };
}

/// 接入默认物品表的工业类分组，顺序即追加顺序。
pub const INDUSTRY_GROUPS: &[ShardGroup] = &[
    group!("industry-chemistry"),
    group!("industry-materials-1"),
    group!("industry-materials-2"),
    group!("industry-materials-3"),
    group!("industry-materials-4"),
    group!("industry-materials-5"),
    group!("industry-materials-6"),
    group!("industry-materials-7"),
    group!("industry-materials-8"),
    group!("industry-misc"),
    group!("industry-ore"),
    group!("industry-structures-1"),
    group!("industry-structures-2"),
    group!("power-energy-storage"),
    group!("power-enriched-fuel-reactor"),
    group!("power-fission-core"),
    group!("power-fuel-generators"),
    group!("power-fusion"),
    group!("power-grid-transmission"),
    group!("power-kinetic-renewables"),
    group!("power-large-turbines"),
    group!("power-long-range-transmission"),
    group!("power-materials"),
    group!("power-misc"),
    group!("power-pumped-storage"),
    group!("power-readme"),
    group!("power-steam-boilers"),
    group!("power-waste-to-power"),
    group!("logistics-bulk-barrels"),
    group!("logistics-bundled-conduits"),
    group!("logistics-drawers"),
    group!("logistics-early-pipes"),
    group!("logistics-machine-covers"),
    group!("logistics-misc-1"),
    group!("logistics-misc-2"),
    group!("logistics-misc-3"),
    group!("logistics-routed-pipes"),
    group!("logistics-transfer-nodes"),
    group!("world-biome-catalog"),
    group!("world-deep-ruins"),
    group!("world-excavation-rig"),
    group!("world-frontier-islands"),
    group!("world-gate-network"),
    group!("world-gated-realm"),
    group!("world-mobile-stations"),
    group!("world-orbital-mining"),
    group!("world-ore"),
    group!("world-pocket-plots"),
    group!("world-region-access"),
    group!("world-region-environments"),
    group!("world-region-ore-tables"),
    group!("world-remote-extractor"),
    group!("world-survey-map"),
    group!("world-underground-fluids"),
    // 洁净车间分组最后接入：排在它前面的物品与方块编号保持不变。
    group!("industry-circuits"),
    // 手摇发电机：放在最后，前面的物品与方块编号保持不变。
    group!("power-hand-crank"),
    // 后期内容分组（phase:later）：全部追加在末尾，前面的物品与方块编号保持不变。
    group!("industry-chemistry-later"),
    group!("industry-cls-machine-later"),
    group!("industry-cls-material-later"),
    group!("industry-misc-later"),
    group!("industry-ore-later"),
    group!("industry-structures-later"),
    group!("power-energy-storage-later"),
    group!("power-fission-core-later"),
    group!("power-fusion-later"),
    group!("power-grid-transmission-later"),
    group!("power-misc-later"),
    group!("power-power-monitoring-later"),
    group!("power-steam-boilers-later"),
    group!("logistics-drawers-later"),
    group!("logistics-machine-covers-later"),
    group!("logistics-misc-later"),
    group!("logistics-routed-pipes-later"),
    group!("logistics-x-later"),
    // 世界类后期分组：物品进物品表，方块与触发暂不登记（与 world- 前期分组一致）。
    group!("world-biome-catalog-later"),
    group!("world-deep-ruins-later"),
    group!("world-gate-network-later"),
    group!("world-gated-realm-later"),
    group!("world-misc-later"),
    group!("world-mobile-stations-later"),
    group!("world-orbital-mining-later"),
    group!("world-pocket-plots-later"),
    group!("world-region-access-later"),
    group!("world-survey-map-later"),
    group!("world-terrain-generation-later"),
];
