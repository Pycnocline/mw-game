//! 分片装配用的内置分组表。工业类表 [`INDUSTRY_GROUPS`] 固定顺序为 industry、power、logistics、world，
//! 组内按目录名升序；`industry-circuits` 是例外，排在最后。魔法与终局各有一张表，只含带 `item` 或
//! `block` 条目的分组，由 `shard_extra` 接入。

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
    // 工具与装备后期分组（phase:later）：追加在末尾，前面的物品与方块编号保持不变。
    group!("tools-animated-doors-later"),
    group!("tools-area-builder-later"),
    group!("tools-base-turrets-later"),
    group!("tools-block-variants-later-1"),
    group!("tools-block-variants-later-2"),
    group!("tools-blueprint-projection-later"),
    group!("tools-catwalks-later"),
    group!("tools-claims-and-homes-later"),
    group!("tools-coin-exchange-later"),
    group!("tools-display-furniture-later"),
    group!("tools-expedition-pack-later"),
    group!("tools-floodlights-later"),
    group!("tools-floor-markings-later"),
    group!("tools-guide-pages-later"),
    group!("tools-hostile-fauna-later"),
    group!("tools-inventory-sorting-later"),
    group!("tools-look-at-info-later"),
    group!("tools-map-waypoints-later"),
    group!("tools-misc-later-1"),
    group!("tools-misc-later-2"),
    group!("tools-mob-variants-later"),
    group!("tools-modular-armor-later"),
    group!("tools-modular-tools-later"),
    group!("tools-neutral-anger-later"),
    group!("tools-powered-suit-later"),
    group!("tools-puzzle-vaults-later"),
    group!("tools-quest-guidance-later"),
    group!("tools-reward-bags-later"),
    group!("tools-tool-material-traits-later"),
    group!("tools-trophies-later"),
    group!("tools-utility-blocks-later"),
    // 生物类后期分组（phase:later）：追加在末尾，前面的编号不变。
    group!("bio-cls-comb-later"),
    group!("bio-cls-crop-later"),
    group!("bio-cls-dish-later-1"),
    group!("bio-cls-dish-later-2"),
    group!("bio-cls-dish-later-3"),
    group!("bio-cls-field-later"),
    group!("bio-cls-ingredient-later"),
    group!("bio-cls-machine-later"),
    group!("bio-cls-module-later"),
    group!("bio-cls-rule-later"),
    group!("bio-cls-seed-later"),
    group!("bio-cls-supply-later-1"),
    group!("bio-cls-supply-later-2"),
    group!("bio-cls-tool-later"),
];

/// 终局包（`endgame`）接入的分组：只含带 `item` 或 `block` 条目的分组，按目录名升序。
/// `fluid` 与 `data` 条目（流体、预设、任务、升级）不接，所以 fluid、preset、quest、upgrade 与 misc 分组不在表里。
pub const ENDGAME_GROUPS: &[ShardGroup] = &[
    group!("endgame-cls-component-1"),
    group!("endgame-cls-component-2"),
    group!("endgame-cls-component-later"),
    group!("endgame-cls-decor-later"),
    group!("endgame-cls-dense-core"),
    group!("endgame-cls-reward"),
    group!("endgame-cls-reward-later"),
    group!("endgame-cls-structure-1"),
    group!("endgame-cls-structure-2"),
    group!("endgame-cls-structure-later"),
];

/// 魔法包（`magic`）接入的分组：先是更早合入的 7 个 -later 分组（PR #1602 接入），
/// 之后按目录名升序追加其余 16 个魔法分组（只含带 `item` 或 `block` 条目的分组）。
/// 前面的编号不变；新增分组只能追加在表末尾。
pub const MAGIC_GROUPS: &[ShardGroup] = &[
    group!("magic-enchantment-overcharge-later"),
    group!("magic-essence-network-storage-later"),
    group!("magic-essence-research-later"),
    group!("magic-flower-mana-network-later"),
    group!("magic-life-essence-altar-later"),
    group!("magic-misc-later"),
    group!("magic-ritual-circles-later"),
    group!("magic-automation-arms"),
    group!("magic-body-augment-slots"),
    group!("magic-corruption-tier-gear"),
    group!("magic-enchantment-overcharge"),
    group!("magic-essence-network-storage"),
    group!("magic-essence-research-1"),
    group!("magic-essence-research-2"),
    group!("magic-fiber-weaving-equipment"),
    group!("magic-flower-mana-network"),
    group!("magic-infusion-interface"),
    group!("magic-life-essence-altar"),
    group!("magic-life-essence-gear"),
    group!("magic-misc"),
    group!("magic-ritual-circles-1"),
    group!("magic-ritual-circles-2"),
    group!("magic-wand-industrial-assembly"),
];

/// 世界扩展包（`worldext`）接入的后期分组：只含会进世界生成的方块（地形、地貌带、勘测露头、深层遗迹），
/// 按目录名升序。物品早已随 [`INDUSTRY_GROUPS`] 接入，这里只登记方块与同名放置物品。
/// 新分组只能在表末尾追加，前面的方块编号不变。
pub const WORLDEXT_GROUPS: &[ShardGroup] = &[
    group!("world-biome-catalog-later"),
    group!("world-deep-ruins-later"),
    group!("world-survey-map-later"),
    group!("world-terrain-generation-later"),
];
