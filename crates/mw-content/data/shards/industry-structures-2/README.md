# industry-structures-2 分片

结构配套 20 项：12 种结构蓝图、炉衬 t1–t3、煤、烟尘、耐火砖、冷却液、温水。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.controller_prefix`、`controller_tier_min/max` | 蓝图对应的控制器 id 前缀与档位范围，控制器 id 为 `<前缀>_t<档位>` |
| `fields.projectable` | 可在世界中投影预览 |
| `fields.max_mdeg` | 炉衬最高炉温，毫度（2,000、3,000、4,500 度） |
| `fields.batches_per_brick` | 每块耐火砖支撑的批数，开第 1、21、41……批时扣 1 块 |
| `fields.category/processing_tier/hardness/conductive/forms` | 材料属性，煤为矿物、加工档 0、硬度 2、不导电，有粉与碎粉 |
| `fields.cooler_ml_per_ingot`、`room_ml_per_s` | 冷却液用量：冷却器每块热锭 30 毫升，机房每秒 10 毫升 |
| `fields.port`、`reprocess_to/from` | 烟尘、耐火砖对应的端口与再处理关系 |

规则见 `mw_structure::industry_structures_2`。蓝图与控制器的档位范围取自设计文档 `docs/design/industry-core/content.md` 第 2.1 节（提案状态），炉衬温度、耐火砖与冷却液用量取自 Issue 说明列。

## 待设计

- 烟尘再处理成碳粉的配方（比例、耗时、机器）：没有给出数值，没有编造；`base:powder_carbon` 不在本分片。
- 温水回流的体积与循环路径：只写“可循环”，没有数值。
- 12 种蓝图各自的外壳格、端口与伸缩段内容：属于蓝图数据，不在本分片。
- 蓝图与空白蓝图的合成或抄写配方：没有给出。
- 煤的粉碎配方和燃料热值：没有给出。
