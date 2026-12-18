# 内容任务分组表

由内容登记册（`crates/mw-content/data/catalog/`）按“类别 → 设计篇 → 阶段”分组生成，每组一个“内容 ·”Issue，数据写进 `crates/mw-content/data/shards/<分组号>/`。预期 id 清单见 `crates/mw-content/data/shard-plan.json`。

已排除：阶段 skip 的 19 条、由他类登记的 44 条、已在游戏里存在的 101 条（登记册 `existing`）。在途工作（#403 魔法谐质内核、#404 终局、#527 副手等）相关分组标 `blocked`。

| 类别 | 分组数 | 登记条目 | 展开 id | ready | blocked |
| --- | ---: | ---: | ---: | ---: | ---: |
| 农业与生物 bio | 29 | 609 | 609 | 14 | 15 |
| 魔法 magic | 23 | 386 | 386 | 12 | 11 |
| 电力 power | 22 | 264 | 264 | 15 | 7 |
| 物流 logistics | 15 | 154 | 257 | 10 | 5 |
| 世界与采掘 world | 27 | 290 | 509 | 16 | 11 |
| 工具与装备 tools | 40 | 425 | 814 | 9 | 31 |
| 终局 endgame | 15 | 240 | 297 | 0 | 15 |
| 工业核心 industry | 21 | 163 | 600 | 15 | 6 |
| 合计 | 192 | 2531 | 3736 | 91 | 101 |

## 全部分组

| 分组号 | 类别 | 阶段 | 条目 | id 数 | 难度 | 状态 | 参考包 |
| --- | --- | --- | ---: | ---: | --- | --- | --- |
| `bio-breeding-genome` | bio | first | 34 | 34 | hard | ready | `mw-genome` |
| `bio-cls-comb-later` | bio | later | 17 | 17 | easy | blocked | `mw-crops` |
| `bio-cls-crop-later` | bio | later | 20 | 20 | easy | blocked | `mw-crops` |
| `bio-cls-dish-later-1` | bio | later | 30 | 30 | easy | blocked | `mw-diet` |
| `bio-cls-dish-later-2` | bio | later | 30 | 30 | easy | blocked | `mw-diet` |
| `bio-cls-dish-later-3` | bio | later | 25 | 25 | easy | blocked | `mw-diet` |
| `bio-cls-field-later` | bio | later | 23 | 23 | easy | blocked | `mw-crops` |
| `bio-cls-ingredient-later` | bio | later | 12 | 12 | easy | blocked | `mw-crops` |
| `bio-cls-machine-later` | bio | later | 31 | 31 | hard | blocked | `mw-crops` |
| `bio-cls-module-later` | bio | later | 15 | 15 | easy | blocked | `mw-crops` |
| `bio-cls-rule-later` | bio | later | 6 | 6 | medium | blocked | `mw-crops` |
| `bio-cls-seed-later` | bio | later | 20 | 20 | easy | blocked | `mw-crops` |
| `bio-cls-supply-later-1` | bio | later | 30 | 30 | easy | blocked | `mw-crops` |
| `bio-cls-supply-later-2` | bio | later | 18 | 18 | easy | blocked | `mw-crops` |
| `bio-cls-tool-later` | bio | later | 6 | 6 | easy | blocked | `mw-crops` |
| `bio-creature-yield` | bio | first | 18 | 18 | medium | ready | `mw-husbandry` |
| `bio-crop-crossing` | bio | first | 33 | 33 | easy | ready | `mw-crops` |
| `bio-culture-vat` | bio | first | 17 | 17 | easy | ready | `mw-culture` |
| `bio-garden-and-dishes-1` | bio | first | 30 | 30 | easy | ready | `mw-diet` |
| `bio-garden-and-dishes-2` | bio | first | 30 | 30 | easy | ready | `mw-diet` |
| `bio-garden-and-dishes-3` | bio | first | 30 | 30 | easy | ready | `mw-diet` |
| `bio-garden-and-dishes-4` | bio | first | 12 | 12 | easy | ready | `mw-diet` |
| `bio-gene-industry` | bio | first | 13 | 13 | easy | ready | `mw-genome` |
| `bio-genetics-lab` | bio | first | 34 | 34 | hard | ready | `mw-genome` |
| `bio-greenhouse-array` | bio | first | 9 | 9 | hard | ready | `mw-crops` |
| `bio-themed-species` | bio | first | 21 | 21 | easy | ready | `mw-crops` |
| `bio-wild-flora` | bio | first | 10 | 10 | easy | ready | `mw-crops` |
| `endgame-cls-component-1` | endgame | first | 30 | 33 | easy | blocked | `mw-endgame` |
| `endgame-cls-component-2` | endgame | first | 9 | 21 | easy | blocked | `mw-endgame` |
| `endgame-cls-component-later` | endgame | later | 6 | 8 | easy | blocked | `mw-endgame` |
| `endgame-cls-decor-later` | endgame | later | 32 | 32 | easy | blocked | `mw-endgame` |
| `endgame-cls-dense-core` | endgame | first | 13 | 13 | easy | blocked | `mw-endgame` |
| `endgame-cls-fluid` | endgame | first | 10 | 16 | easy | blocked | `mw-endgame` |
| `endgame-cls-preset-later` | endgame | later | 8 | 8 | medium | blocked | `mw-endgame` |
| `endgame-cls-quest-later` | endgame | later | 13 | 13 | medium | blocked | `mw-endgame` |
| `endgame-cls-reward` | endgame | first | 11 | 11 | easy | blocked | `mw-endgame` |
| `endgame-cls-reward-later` | endgame | later | 12 | 12 | easy | blocked | `mw-endgame` |
| `endgame-cls-structure-1` | endgame | first | 25 | 45 | hard | blocked | `mw-endgame` |
| `endgame-cls-structure-2` | endgame | first | 29 | 41 | hard | blocked | `mw-endgame` |
| `endgame-cls-structure-later` | endgame | later | 29 | 31 | hard | blocked | `mw-endgame` |
| `endgame-cls-upgrade` | endgame | first | 12 | 12 | medium | blocked | `mw-endgame` |
| `industry-chemistry` | industry | first | 13 | 23 | easy | ready | `mw-machine` |
| `industry-chemistry-later` | industry | later | 8 | 12 | easy | blocked | `mw-machine` |
| `industry-circuits` | industry | first | 9 | 20 | easy | ready | `mw-machine` |
| `industry-cls-machine-later` | industry | later | 7 | 28 | hard | blocked | `mw-machine` |
| `industry-cls-material-later` | industry | later | 6 | 6 | easy | blocked | `mw-machine` |
| `industry-materials-1` | industry | first | 6 | 32 | hard | ready | `mw-machine` |
| `industry-materials-2` | industry | first | 1 | 31 | easy | ready | `mw-machine` |
| `industry-materials-3` | industry | first | 1 | 30 | easy | ready | `mw-machine` |
| `industry-materials-4` | industry | first | 1 | 24 | easy | ready | `mw-machine` |
| `industry-materials-5` | industry | first | 1 | 27 | easy | ready | `mw-machine` |
| `industry-materials-6` | industry | first | 2 | 45 | easy | ready | `mw-machine` |
| `industry-materials-7` | industry | first | 2 | 45 | easy | ready | `mw-machine` |
| `industry-materials-8` | industry | first | 12 | 41 | easy | ready | `mw-machine` |
| `industry-materials-9` | industry | first | 6 | 30 | easy | ready | `mw-machine` |
| `industry-ore` | industry | first | 8 | 33 | hard | ready | `mw-machine` |
| `industry-ore-later` | industry | later | 6 | 8 | hard | blocked | `mw-machine` |
| `industry-structures-1` | industry | first | 12 | 41 | hard | ready | `mw-structure` |
| `industry-structures-2` | industry | first | 7 | 20 | easy | ready | `mw-structure` |
| `industry-structures-later` | industry | later | 9 | 9 | easy | blocked | `mw-structure` |
| `logistics-bulk-barrels` | logistics | first | 6 | 6 | easy | ready | `mw-logistics` |
| `logistics-bundled-conduits` | logistics | first | 7 | 14 | easy | ready | `mw-logistics` |
| `logistics-drawers` | logistics | first | 6 | 8 | easy | ready | `mw-logistics` |
| `logistics-drawers-later` | logistics | later | 6 | 8 | easy | blocked | `mw-logistics` |
| `logistics-early-pipes` | logistics | first | 13 | 20 | hard | ready | `mw-logistics` |
| `logistics-machine-covers` | logistics | first | 7 | 19 | easy | ready | `mw-logistics` |
| `logistics-machine-covers-later` | logistics | later | 9 | 9 | easy | blocked | `mw-logistics` |
| `logistics-routed-pipes` | logistics | first | 6 | 6 | easy | ready | `mw-pathfind` |
| `logistics-routed-pipes-later` | logistics | later | 8 | 10 | easy | blocked | `mw-pathfind` |
| `logistics-transfer-nodes` | logistics | first | 6 | 6 | hard | ready | `mw-logistics` |
| `logistics-x-later` | logistics | later | 17 | 17 | easy | blocked | `mw-logistics` |
| `magic-automation-arms` | magic | first | 6 | 6 | hard | ready | `mw-magic` |
| `magic-body-augment-slots` | magic | first | 10 | 10 | medium | ready | `mw-gear` |
| `magic-corruption-tier-gear` | magic | first | 8 | 8 | medium | ready | `mw-gear` |
| `magic-enchantment-overcharge` | magic | first | 17 | 17 | medium | ready | `mw-gear` |
| `magic-enchantment-overcharge-later` | magic | later | 6 | 6 | easy | blocked | `mw-gear` |
| `magic-essence-network-storage` | magic | first | 8 | 8 | hard | blocked | `mw-magic` |
| `magic-essence-network-storage-later` | magic | later | 6 | 6 | hard | blocked | `mw-magic` |
| `magic-essence-research-1` | magic | first | 30 | 30 | medium | blocked | `mw-magic` |
| `magic-essence-research-2` | magic | first | 11 | 11 | medium | blocked | `mw-magic` |
| `magic-essence-research-later` | magic | later | 27 | 27 | medium | blocked | `mw-magic` |
| `magic-fiber-weaving-equipment` | magic | first | 20 | 20 | easy | ready | `mw-gear` |
| `magic-flower-mana-network` | magic | first | 9 | 9 | hard | ready | `mw-magic` |
| `magic-flower-mana-network-later` | magic | later | 8 | 8 | hard | blocked | `mw-magic` |
| `magic-infusion-interface` | magic | first | 8 | 8 | hard | blocked | `mw-magic` |
| `magic-life-essence-altar` | magic | first | 20 | 20 | hard | ready | `mw-rites` |
| `magic-life-essence-altar-later` | magic | later | 12 | 12 | hard | blocked | `mw-rites` |
| `magic-life-essence-gear` | magic | first | 30 | 30 | easy | ready | `mw-gear` |
| `magic-ritual-circles-1` | magic | first | 30 | 30 | medium | ready | `mw-rites` |
| `magic-ritual-circles-2` | magic | first | 17 | 17 | easy | ready | `mw-rites` |
| `magic-ritual-circles-later` | magic | later | 24 | 24 | hard | blocked | `mw-rites` |
| `magic-wand-industrial-assembly` | magic | first | 19 | 19 | medium | ready | `mw-gear` |
| `power-readme` | power | first | 7 | 7 | hard | ready | `mw-power` |
| `power-energy-storage` | power | first | 16 | 16 | hard | ready | `mw-gridstore` |
| `power-energy-storage-later` | power | later | 15 | 15 | hard | blocked | `mw-gridstore` |
| `power-enriched-fuel-reactor` | power | first | 12 | 12 | easy | ready | `mw-reactor` |
| `power-fission-core` | power | first | 6 | 6 | hard | ready | `mw-reactor` |
| `power-fission-core-later` | power | later | 11 | 11 | hard | blocked | `mw-reactor` |
| `power-fuel-generators` | power | first | 9 | 9 | easy | ready | `mw-thermal` |
| `power-fusion` | power | first | 13 | 13 | hard | ready | `mw-reactor` |
| `power-fusion-later` | power | later | 8 | 8 | hard | blocked | `mw-reactor` |
| `power-grid-transmission` | power | first | 11 | 11 | easy | ready | `mw-gridstore` |
| `power-grid-transmission-later` | power | later | 6 | 6 | hard | blocked | `mw-gridstore` |
| `power-kinetic-renewables` | power | first | 7 | 7 | hard | ready | `mw-thermal` |
| `power-large-turbines` | power | first | 8 | 8 | hard | ready | `mw-thermal` |
| `power-long-range-transmission` | power | first | 28 | 28 | hard | ready | `mw-gridstore` |
| `power-materials` | power | first | 31 | 31 | easy | ready | `mw-power` |
| `power-power-monitoring-later` | power | later | 12 | 12 | hard | blocked | `mw-gridstore` |
| `power-pumped-storage` | power | first | 6 | 6 | hard | ready | `mw-gridstore` |
| `power-steam-boilers` | power | first | 6 | 6 | hard | ready | `mw-thermal` |
| `power-steam-boilers-later` | power | later | 10 | 10 | hard | blocked | `mw-thermal` |
| `power-waste-to-power` | power | first | 9 | 9 | easy | ready | `mw-reactor` |
| `tools-accessory-slots` | tools | first | 6 | 16 | medium | ready | `mw-gear` |
| `tools-animated-doors-later` | tools | later | 18 | 22 | medium | blocked | `mw-items` |
| `tools-area-builder-later` | tools | later | 9 | 11 | medium | blocked | `mw-gear` |
| `tools-backpacks` | tools | first | 7 | 8 | medium | ready | `mw-items` |
| `tools-base-turrets-later` | tools | later | 12 | 14 | medium | blocked | `mw-combat` |
| `tools-block-variants-later-1` | tools | later | 11 | 43 | medium | blocked | `mw-items` |
| `tools-block-variants-later-2` | tools | later | 14 | 43 | medium | blocked | `mw-items` |
| `tools-blueprint-projection-later` | tools | later | 10 | 10 | medium | blocked | `mw-gear` |
| `tools-catwalks-later` | tools | later | 13 | 22 | easy | blocked | `mw-items` |
| `tools-claims-and-homes-later` | tools | later | 17 | 19 | medium | blocked | `mw-claims` |
| `tools-coin-exchange-later` | tools | later | 7 | 10 | medium | blocked | `mw-economy` |
| `tools-display-furniture-later` | tools | later | 10 | 17 | easy | blocked | `mw-items` |
| `tools-expedition-pack-later` | tools | later | 6 | 6 | medium | blocked | `mw-items` |
| `tools-floodlights-later` | tools | later | 13 | 14 | medium | blocked | `mw-items` |
| `tools-floor-markings-later` | tools | later | 12 | 43 | medium | blocked | `mw-items` |
| `tools-guide-pages-later` | tools | later | 7 | 18 | medium | blocked | `mw-items` |
| `tools-hostile-fauna-later` | tools | later | 19 | 20 | medium | blocked | `mw-combat` |
| `tools-inventory-sorting` | tools | first | 6 | 6 | medium | ready | `mw-items` |
| `tools-inventory-sorting-later` | tools | later | 6 | 6 | medium | blocked | `mw-items` |
| `tools-look-at-info-later` | tools | later | 8 | 8 | medium | blocked | `mw-items` |
| `tools-map-waypoints` | tools | first | 7 | 12 | medium | ready | `mw-items` |
| `tools-map-waypoints-later` | tools | later | 8 | 8 | medium | blocked | `mw-items` |
| `tools-mob-variants-later` | tools | later | 8 | 28 | medium | blocked | `mw-combat` |
| `tools-modular-armor-later` | tools | later | 10 | 33 | medium | blocked | `mw-gear` |
| `tools-modular-tools-1` | tools | first | 5 | 5 | medium | ready | `mw-gear` |
| `tools-modular-tools-2` | tools | first | 1 | 63 | easy | ready | `mw-gear` |
| `tools-modular-tools-3` | tools | first | 17 | 52 | easy | ready | `mw-gear` |
| `tools-modular-tools-later` | tools | later | 8 | 27 | medium | blocked | `mw-gear` |
| `tools-neutral-anger-later` | tools | later | 8 | 8 | medium | blocked | `mw-combat` |
| `tools-powered-suit-later` | tools | later | 12 | 14 | medium | blocked | `mw-gear` |
| `tools-puzzle-vaults-later` | tools | later | 19 | 24 | medium | blocked | `mw-items` |
| `tools-quest-guidance` | tools | first | 7 | 23 | medium | ready | `mw-economy` |
| `tools-quest-guidance-later` | tools | later | 9 | 15 | medium | blocked | `mw-economy` |
| `tools-reward-bags-later` | tools | later | 6 | 14 | medium | blocked | `mw-economy` |
| `tools-tool-material-traits-later` | tools | later | 8 | 12 | medium | blocked | `mw-gear` |
| `tools-trophies-later` | tools | later | 11 | 19 | medium | blocked | `mw-items` |
| `tools-utility-blocks-later` | tools | later | 8 | 8 | easy | blocked | `mw-items` |
| `world-biome-catalog` | world | first | 7 | 9 | easy | ready | `mw-worldgen` |
| `world-biome-catalog-later` | world | later | 6 | 16 | hard | blocked | `mw-worldgen` |
| `world-deep-ruins` | world | first | 7 | 16 | hard | ready | `mw-ruins` |
| `world-deep-ruins-later` | world | later | 6 | 6 | hard | blocked | `mw-ruins` |
| `world-excavation-rig` | world | first | 12 | 24 | hard | ready | `mw-oredist` |
| `world-frontier-islands` | world | first | 14 | 22 | hard | ready | `mw-ruins` |
| `world-gate-network` | world | first | 10 | 13 | easy | ready | `mw-gates` |
| `world-gate-network-later` | world | later | 7 | 7 | medium | blocked | `mw-gates` |
| `world-gated-realm` | world | first | 11 | 44 | medium | ready | `mw-gates` |
| `world-gated-realm-later` | world | later | 9 | 19 | medium | blocked | `mw-gates` |
| `world-mobile-stations` | world | first | 11 | 16 | hard | ready | `mw-oredist` |
| `world-mobile-stations-later` | world | later | 6 | 6 | hard | blocked | `mw-oredist` |
| `world-orbital-mining` | world | first | 11 | 17 | hard | ready | `mw-oredist` |
| `world-orbital-mining-later` | world | later | 11 | 16 | hard | blocked | `mw-oredist` |
| `world-ore` | world | first | 7 | 23 | hard | ready | `mw-oredist` |
| `world-pocket-plots` | world | first | 12 | 15 | easy | ready | `mw-ruins` |
| `world-pocket-plots-later` | world | later | 9 | 12 | easy | blocked | `mw-ruins` |
| `world-region-access` | world | first | 19 | 33 | hard | ready | `mw-gates` |
| `world-region-access-later` | world | later | 12 | 16 | hard | blocked | `mw-gates` |
| `world-region-environments` | world | first | 30 | 46 | hard | ready | `mw-worldgen` |
| `world-region-ore-tables` | world | first | 8 | 23 | hard | ready | `mw-oredist` |
| `world-remote-extractor` | world | first | 6 | 9 | hard | ready | `mw-oredist` |
| `world-survey-map` | world | first | 7 | 10 | hard | ready | `mw-survey` |
| `world-survey-map-later` | world | later | 7 | 11 | medium | blocked | `mw-survey` |
| `world-terrain-generation-later` | world | later | 12 | 19 | hard | blocked | `mw-worldgen` |
| `world-underground-fluids` | world | first | 10 | 18 | hard | ready | `mw-fluidfield` |
| `bio-misc` | bio | first | 19 | 19 | medium | ready | `mw-crops` |
| `bio-misc-later` | bio | later | 16 | 16 | medium | blocked | `mw-crops` |
| `endgame-misc-later` | endgame | later | 1 | 1 | easy | blocked | `mw-endgame` |
| `industry-misc` | industry | first | 19 | 49 | hard | ready | `mw-machine` |
| `industry-misc-later` | industry | later | 27 | 46 | hard | blocked | `mw-machine` |
| `logistics-misc-1` | logistics | first | 18 | 44 | easy | ready | `mw-logistics` |
| `logistics-misc-2` | logistics | first | 10 | 42 | easy | ready | `mw-logistics` |
| `logistics-misc-3` | logistics | first | 5 | 12 | easy | ready | `mw-logistics` |
| `logistics-misc-later` | logistics | later | 30 | 36 | hard | blocked | `mw-logistics` |
| `magic-misc` | magic | first | 31 | 31 | hard | ready | `mw-magic` |
| `magic-misc-later` | magic | later | 29 | 29 | easy | blocked | `mw-magic` |
| `power-misc` | power | first | 5 | 5 | hard | ready | `mw-power` |
| `power-misc-later` | power | later | 28 | 28 | hard | blocked | `mw-power` |
| `tools-misc` | tools | first | 19 | 24 | medium | ready | `mw-items` |
| `tools-misc-later-1` | tools | later | 23 | 44 | medium | blocked | `mw-items` |
| `tools-misc-later-2` | tools | later | 20 | 25 | medium | blocked | `mw-items` |
| `world-misc-later` | world | later | 23 | 43 | hard | blocked | `mw-worldgen` |
