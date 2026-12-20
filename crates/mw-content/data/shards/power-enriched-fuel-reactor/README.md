# power-enriched-fuel-reactor 分片

富集燃料堆 12 项：控制器、堆壳、冷却液口、增益液口、废液口，一至四号富集液，冷却液、增益液、惰性废液。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | 方块 `controller`、`casing`、`port`；流体 `coolant`、`booster`、`waste` |
| `fields.port_level`、`port_count`、`output_cap` | 控制器发电口能级、个数与合计输出上限（单位/秒） |
| `fields.burn` | `on_demand`：按需燃烧，负载为 0 不烧 |
| `fields.port` | 端口种类：`coolant`、`booster`、`waste` |
| `fields.coolant_ml_per_100_units` | 每输出 100 单位耗冷却液毫升数 |
| `fields.booster_ml_per_10_fuel_ml`、`output_bonus_pct` | 每 10 毫升燃料额外耗增益液毫升数，与多发百分比 |
| `fields.waste_ml_per_ml_fuel`、`full_limits_burn` | 每毫升燃料产废液毫升数；废液仓满时燃烧受限 |
| `fields.units_per_ml` | 富集液每毫升发电量（单位） |
| `fields.recipes` | 燃烧配方：每毫升燃料产生 `energy_units`，产出等量废液；`per: ml_fuel` |

规则见 `mw_reactor::power_enriched_fuel_reactor`；逐毫秒运行与存档沿用 `mw_reactor::enriched`。

## 暂定

没有条目标 `provisional`：Issue 说明列没有“暂定”或“提议”的数值。

## 待设计

- 燃烧配方耗时：按需燃烧没有固定节拍，Issue 未给数值，`recipes` 不含 `ms`。
- 四号富集液“需聚变产物”：只记 `needs_fusion_product`，精炼配方的输入与数量由化工篇给出，没有编造。
- 一至三号富集液的精炼配方、冷却液与增益液的制造配方：Issue 未给出。
- 冷却液、增益液、废液口各自的缓存容量与吞吐：Issue 未给出，规则只接收调用方传入的量。
- 控制器的结构蓝图（堆壳格、端口位置）：属于方块登记与蓝图数据，不在本分片。
