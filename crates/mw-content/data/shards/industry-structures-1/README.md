# industry-structures-1 分片

结构核心 41 项：冷却器 t2–t4、冶炼炉控制器 t1–t4、结构外壳 t1–t7、物料口、流体口与能量口各 t1–t7、耗材口、排放口、炉膛节、空白蓝图。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | `cooler`、`controller`、`shell`、`chamber` |
| `fields.port` | 端口种类：`item_in`、`item_out`、`fluid_in`、`fluid_out`、`power`、`supply`、`exhaust` |
| `fields.max_supply_tier` | 外壳、控制器、能量口可达的供电等级上限，等于条目档位 |
| `fields.ms_per_ingot`、`coolant_ml_per_ingot` | 冷却器每块热锭耗时（毫秒）与冷却液（毫升），t2 至 t4 相同 |
| `fields.recipes` | 冷却器配方，`per: hot_ingot` 表示按每块热锭计，副产流体为 `base:warm_water` |
| `fields.segment_min/max/base_stations/segments_per_extra_station` | 炉膛节数范围与工位规则 |
| `fields.rise_mdeg_per_ms` 等 | 动态炉温参数，毫度记账 |

规则见 `mw_structure::industry_structures_1`。

## 暂定

冶炼炉控制器条目标 `provisional: true`：升温每秒 100 度、保温为加热功率四分之一、降温每秒 50 度、超温奖励（每超 500 度减 10%，最多 30%）均取自设计文档 `docs/design/industry-core/structures.md`，该文档状态为提案。炉衬最高温度和耐火砖消耗在 industry-structures-2。

## 待设计

- 冷却器回流温水的体积：Issue 只写“产出温水”，未给数值，没有编造。
- 冷却器是否并行处理多块热锭：规则暂按逐块冷却。
- 冷却器 t3、t4 与 t2 的差异：没有给出数值，三档相同。
- 流体口每秒吞吐：随流体件档位，数值留给化工篇（见 power-materials 待设计）。
- 排放口容量与每批副产物量：没有给出数值，规则只接收调用方传入的量。
- 冶炼炉控制器 t1 至 t4 的差异，除供电等级上限外未给数值。
- 各结构的蓝图内容（外壳格、端口位置）：属于方块登记与蓝图数据，不在本分片。

## 接线与暂定布局（待设计）

以下条目已接进单机运转，数值与布局均为暂定，待设计：

- 冶炼结构蓝图 `mw_structure::smelter_blueprint`（布局暂定）：控制器在原点，上、下、一侧各一格外壳，另一侧（+z）一格必需的能量口；炉膛沿 +x 伸出，每节一格 `base:smelter_chamber` 加上、下与两侧四格外壳，末节后一格外壳作端盖。段数 3 至 7 节，工位数按本分片 `chamber_stations` 规则（3、4 节 1 个，5、6 节 2 个，7 节 3 个）。外壳 1 至 7 档、能量口 1 至 7 档都可用，实际供电档位取控制器与能量口中较低者。
- 成形后在控制器位置生成 `mw_machine::Furnace`：升温、降温、保温、超温奖励由其固定实现，与本分片控制器字段一致；加热功率每档乘 3（一档 20、二档 60、三档 180、四档 540，每秒单位）、每个工位运行功率每档乘 3（一档 6）、配方最低炉温 1000 度、基础工时 4000 毫秒，均集中在 `mw_content::shard_items::smelter_balance`，待平衡。耐火砖每 20 批一块，取自 `industry-structures-2`。
- 冷却器 t2 至 t4 是普通工场机器：一个工位逐块冷却，每块 5000 毫秒、冷却液 30 毫升（取自本分片冷却器条目），同时放出等量暖水；配方为每种热锭一条（热铁锭出铁锭、热铜锭出铜锭），功率每秒 8、冷却液罐与暖水罐各 2000 毫升，均集中在 `mw_content::shard_items::cooler_balance` 与 `shell_machines.json`，待平衡。三档相同，与上面“冷却器 t3、t4 与 t2 的差异”一致。
- 新增自有命名的热锭物品 `hot_iron_ingot`、`hot_copper_ingot`（暂定，`mw_content::shard_items::HOT_INGOTS`），冷却液 `coolant` 与暖水 `warm_water` 追加在化工表流体末尾。

仍未接、需要设计：

- 热锭的产出途径：冶炼炉成形后只按订单计批数（与窑体一致），不收发物品，所以热锭暂时只能从创造物品栏取得。
- 冶炼结构的物料口、流体口、耗材口、排放口与炉衬：蓝图里没有，炉衬温度上限与耐火砖消耗只有每 20 批一块砖，没有炉衬格。
- 冷却器并行块数、三档差异、暖水回流的循环路径。
- 冷却器未绑定 `mw_machine::Cooler` 与 `CoolingRack`：`Cooler` 是只含计数的独立供电件，没有存档读写，也不是流体管与物品管的端点；冷却器壳改用工场机器与同样的规则（开始一块才扣冷却液、为暖水预留位置、完成时暖水入罐），这样流体管、物品管与存档都能用。已有的冷却架方块仍是 `CoolingRack`。
