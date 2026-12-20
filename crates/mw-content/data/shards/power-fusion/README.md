# power-fusion 分片

聚变环 13 项：一至三代控制器与环体段、聚变料入口、等离子出口、等离子涡轮控制器，甲乙聚变料、高温等离子、冷却等离子。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | `controller`、`segment`、`port`、`turbine`；流体 `feed`、`plasma`、`exhaust` |
| `fields.start_units`、`buffer_units`、`upkeep_per_s` | 聚变环启动能量、缓冲上限（单位）与维持功率（单位/秒） |
| `fields.port`、`tier_min`、`tier_max` | 端口方向（`fluid_in`、`fluid_out`）与适用能级范围 5 至 7（条目 `tier` 记 5） |
| `fields.accepts`、`fields.emits` | 入口接受的聚变料 id；出口输出的等离子 id |
| `fields.port_width`、`output_cap`、`units_per_ml`、`efficiency_pct` | 涡轮发电口宽、输出上限、每毫升等离子值、效率 |
| `fields.recipes` | 涡轮配方：每毫升高温等离子产 720 单位（800 × 90%）并排出等量冷却等离子；`per: ml_plasma` |
| `fields.source`、`reheatable` | 聚变料来自化工篇；冷却等离子可再加热 |

规则见 `mw_reactor::power_fusion`；逐毫秒充能、维持与批次沿用 `mw_reactor::fusion`。

## 暂定

没有条目标 `provisional`：Issue 说明列没有“暂定”或“提议”的数值。

## 待设计

- 聚变环的主配方（甲、乙聚变料用量、耗时、等离子产量）：说明列未给，设计文档只有一代的示例配方，没有写入分片。
- 环体段的数量与环形蓝图、环的能量口个数与吞吐：Issue 未给出。
- 二代、三代配套涡轮：计划里只有一代涡轮（能级 5），没有编造。
- 聚变料入口、等离子出口的吞吐：Issue 未给出。
- 各环体段、控制器的合成配方：Issue 未给出。
- 冷却等离子作工艺热源的热量：交化工篇与大型结构篇。
