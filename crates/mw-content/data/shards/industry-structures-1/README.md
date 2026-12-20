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
