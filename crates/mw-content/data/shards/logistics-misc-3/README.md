# logistics-misc-3 分片

物流零散条目 3/3，共 12 项：箱体框架 t0 至 t3、铜罐与钢罐、储罐升级件 t0 至 t1、罐体衬层 t0 至 t2、液位窗。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类 |
| `fields.for_chest_tier`、`made_from` | 箱体框架是各级箱子的主件，由对应金属板与木料合成 |
| `fields.capacity_ml` | 铜罐 36,000 毫升、钢罐 96,000 毫升 |
| `fields.heat_rating`、`liner` | 铜罐耐中温、钢罐耐高温，由同档罐体衬层决定 |
| `fields.from_tier`、`to_tier`、`in_place`、`keeps_contents` | 储罐升级件就地升一级：陶罐到铜罐、铜罐到钢罐，液体保留 |
| `fields.for_tank_tier`、`sets` | 罐体衬层是各级储罐的主件，决定耐温档 |
| `fields.mount`、`shows` | 液位窗嵌在储罐或单液库上，直接显示液位 |

规则见 `mw_logistics::logistics_misc_3`。陶罐 12,000 毫升、常温是已登记条目，本分片不重复。

## 待设计

- 配方：说明列没有给出任何配方、耗时或所需机器，本分片不含 `fields.recipes`；箱体框架的“对应金属板与木料”各用几块也没有给出。
- “中温”“高温”与物流管耐温档的对应：代码取 `tier::Heat` 的 `Warm`、`Hot`，设计文档未明写，待确认。
- 液位窗的显示精度与外观：没有给出，代码按千分比向下取整。
- 钢罐是否可再升级为单液库：没有给出。
