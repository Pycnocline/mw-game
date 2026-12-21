# world-region-access-later 分片

区域通行后期内容 16 项：星图面板、装配台、加注机、货舱装卸机、着陆旗、探索车部件三件与整车两档、补给垫、奖杯、勘测进度面板、远行控制台、货运发射台燃料口。kind 分布：item 5、block 10、trigger 1。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.lists`、`on_select` | 星图面板列出的列与选中后写入控制台 |
| `fields.parts`、`reports` | 装配台的四类组件与缺件、差级提示 |
| `fields.adjacent_to`、`loads`、`scaled_by` | 加注机贴着发射台，按航段数装燃料与氧化剂 |
| `fields.notices` | 装卸机的提示：舱满、空舱、无目标 |
| `fields.marks_survey_layer`、`affects_production` | 着陆旗只在勘测图层标记，不影响生产与通行 |
| `fields.decides` | 车型档位由底盘决定 |
| `fields.never_traps` | 补给垫没有补给时车辆照常停放 |
| `fields.previews` | 控制台出发前显示往返燃料、载货、缺燃料返程 |
| `fields.when_short`、`reports` | 燃料口缺燃料时该批货不发射并提示缺多少 |
| `fields.region`、`fall_damage`、`parkable_in_sealed_cabin` | 探索车适用区域、无坠落惩罚、可停进密封舱。档位 2–3 的整车数值标 `provisional: true` |

规则见 `mw_gates::world_region_access_later`，通行与燃料沿用 `mw_gates::access` 与 `mw_gates::world_region_access`。

## 待设计

- 星图面板的温度带、气压、辐照数值与区域列表：没有给出，规则只处理通行等级、航段数与勘测数。
- 装配台四类组件的合成配方、各舱级所需能级：能级沿用 `world_region_access::required_energy_level`，组件配方没有给出。
- 加注机的燃料与氧化剂配比：没有给出，规则只返回缺口。
- 探索车货箱容量、速度、油耗与电量：没有给出，本分片不含数值。
- 补给垫每秒补入量：没有给出。
- 下一级舱图纸需要的勘测处数：没有给出，规则由调用方传入。
- 两档整车与部件的装配配方：没有给出，不含 `fields.recipes`。
