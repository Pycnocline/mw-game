# bio-misc 分片

气候探针、繁育图鉴、性状读取器、饮食多样三档、饮食强度三预设、厨房方块（灶台、橱柜、水槽、炊具位、餐桌）、四类营养与营养均衡，共 19 项。规则见 `mw_crops::bio_misc`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | 条目作用：`probe`、`atlas`、`scanner`、`variety`、`preset`、`kitchen_hub`、`storage`、`water`、`cookware_slot`、`decor`、`nutrient` |
| `fields.window`、`distinct_min`、`distinct_max` | 饮食多样统计最近进食次数与不同菜品种数区间 |
| `fields.regen_pct`、`craft_mine_pct`、`craft_speed_pct`、`move_pct`、`melee_pct`、`fall_pct` | 增益百分数；摔落伤害 -20 即减少 20% |
| `fields.min`、`group` | 营养增益的最低营养值与营养类别（`grain`、`produce`、`meat_egg`、`dairy`、`all`） |
| `fields.decay_ms`、`dish_satiety_percent`、`crop_and_breeding_cycle_percent`、`regen_stops_at_zero` | 饮食预设：饱腹降 1 点的毫秒数、菜品饱足值百分比、作物与饲养周期百分比、饱腹为 0 时停止回复 |
| `fields.slots`、`capacity_portions`、`boil_portions_per_use_quarter` | 橱柜格数、水槽容量（份）、“煮”每次用水（1/4 份） |

`provisional: true` 的条目：`base:tool_genome_scanner`（登记册写“可选的便利项，待确认”）。

## 待设计

- 饮食多样二档“另加”：按在一档自然回复 +10% 之上叠加手工制作与采掘 +5% 理解，代码给出 10 与 5；若应只给 +5%，需维护者确认。
- 严格预设下饱腹为 0 时是否停止自然回复：说明列未写，`regen_stops_at_zero` 只在标准写 true，严格不写。
- 严格预设菜品饱足值 75% 的舍入方式：说明列未写，代码向下取整。
- 饱腹值上限、各菜品饱足值、进食后回复多少：未给（菜品数据在厨房与饮食分片）。
- 营养值的计算方式与四类营养的来源：未给，规则只接收四类营养数值。
- 性状读取器的读数内容格式、蜂群与树苗的“表现”字段：未给。
- 灶台汇总厨具存货的范围、一键制作的选择规则、炊具位的具体工艺：未给。
- 橱柜“保留”标记对自动取用的影响：未给。
- 水管接口速率、水槽加水单位之外的吞吐：未给。
- 繁育图鉴的突变行数据（亲本组合与产物表）：未给，由基因库共用。
- 所有配方（`fields.recipes`）：登记册未给，没有编造。
