# bio-cls-field-later 分片

后期的树木原木与树叶（坚果、柑橘、糖枫、巨杉）、野生成树、三种野生蜂巢、野生仙人掌、甘蔗丛、竹丛、葡萄藤、菌丛、香草丛，以及腐殖土、沼泽土，共 23 项。纯数据，不含新规则；采摘再生可用 `mw_crops::RegenSpot` 与 `WildDef`（毫秒，按游戏时间）驱动。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 均为 `field` |
| `fields.role` | `log` 原木、`leaves` 树叶、`wild_tree` 野生成树、`wild_hive` 野生蜂巢、`wild_plant` 野生植物、`soil` 耕地替代方块 |
| `fields.tree`、`sapling` | 树种（`nut`、`citrus`、`maple`、`giant`）与对应树苗物品 |
| `fields.processing` | 原木可加工为 `planks`（木板）与 `fuel`（燃料） |
| `fields.hard` | 仅坚果木原木：质地硬 |
| `fields.timber_percent_of_native` | 仅巨杉原木：出材量相对原生木的百分比，300 即约 3 倍（提议） |
| `fields.pollinated_next_harvest_drop` | 树叶：被授粉后下次收获掉落 `mixed_sapling`（混合树苗） |
| `fields.drops`、`starter_source`、`rare` | 野生成树的掉落物品，是否为该气候区的起始来源，是否稀有 |
| `fields.temp_from`、`temp_to` | 出现的温度带范围：0 寒、1 凉、2 温、3 暖、4 炽（含两端） |
| `fields.habitat` | 出现的地形标签：`wet_lowland`、`deep_cave`、`cold_zone`、`dry_zone`、`waterside`、`humid_zone`、`temperate_zone`、`cave_or_dark`、`grassland` |
| `fields.tap`、`tap_yield` | 野生糖枫装汁嘴后取得的流体 |
| `fields.species`、`princess`、`princess_species`、`drones`、`hive_persists` | 野生蜂巢：品种、每次采集得 `[母蜂, 1]`、母蜂品种、雄蜂数量（`some`，若干）、采集后巢保留 |
| `fields.yield`、`yield_fluid` | 野生植物每次采摘的 `[物品, 数量]`；`yield_fluid` 为 `[流体, [分子, 分母]]`，仙人掌得 1/8 份水 |
| `fields.regen_ms` | 采后再生等待，毫秒：蜂巢 900,000（15 分钟）、仙人掌 600,000、甘蔗丛 900,000、竹丛 720,000、葡萄藤 600,000、菌丛 720,000、香草丛 600,000 |
| `fields.dig_tool`、`dig_result` | 用移栽铲挖回后得到的种子袋 |
| `fields.occasional_drop` | 野生竹丛“偶得”的附加掉落 |
| `fields.climbing` | 野生葡萄藤为攀藤 |
| `fields.replaces`、`nutrient_cap`、`water_radius`、`water_radius_base` | 耕地替代方块：替代 `base:farmland`，养分库存上限，湿润判定距离及其原值 |
| `fields.made_from`、`made_from_items` | 腐殖土在堆肥桶里的原料 `[物品, 数量]`；沼泽土的原料物品 |
| `fields.humid_band_shift`、`humid_band_max` | 沼泽土：作物视为所在格湿度带上调的档数与上限（2 为湿） |

`provisional: true` 的条目：`base:log_giant`（出材约 3 倍）、`base:soil_humus`、`base:soil_bog`（登记册均标“提议”）。

## 待设计

- 雄蜂的具体数量（登记册只写“若干”）；三种蜂的品种基因与母蜂携带的性状；沼蜂、洞蜂、霜蜂暂无独立物品 id，母蜂暂记为 `base:bee_princess` 加 `princess_species`。
- 野生竹丛“偶得竹竿”的概率，以及竹竿暂无物品 id（`occasional_drop` 仅为标签）。
- 野生甘蔗丛“割得”用什么工具：登记册未给，`cut_tool` 未写；野生竹丛、野生坚果树等登记册未写可挖回，`dig_*` 未写。
- “温带”“湿润区”“洞穴深处”“寒带”等地形的区域表窗口：登记册只给描述，温度范围按“凉至暖”“暖至炽”等文字取，湿度与地貌判定由区域表决定。野生葡萄藤“温带”暂取温（2）单带，野生巨杉“寒至凉”取 0 至 1；野生仙人掌“炽至暖”与野生竹丛“暖至炽”取 3 至 4。
- 野生成树的掉落数量、概率与再生；野生巨杉“大量原木”的具体数量；稀有度的出现概率。
- 树叶授粉与混合树苗的概率、混合树苗的物品 id：授粉与嫁接规则不在本分片。
- 腐殖土在堆肥桶里的产出数量与腐熟耗时、沼泽土的原料数量、产出数量与制作机器：登记册未给，`recipes` 未写。
- 腐殖土“湿润判定距离由 4 格增至 6 格”的形状沿用农田的立方范围，高差上限未给。
- 原木加工木板与燃料的比例、燃烧数值：未给。
