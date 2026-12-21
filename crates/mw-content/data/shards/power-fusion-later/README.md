# power-fusion-later 分片

聚变后期内容 8 项：一至三代约束磁体、等离子涡轮外壳、工艺冷却液、5 至 7 级超导线圈。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`structure`、`fluid`、`component` |
| `fields.role` | `magnet`（约束磁体）、`casing`（涡轮外壳） |
| `fields.ring_tier` | 磁体对应的聚变环能级，与 `mw_reactor::power_fusion::RING_SPECS` 的能级一致 |
| `fields.made_from` / `fields.used_by` | 磁体由同级线圈制成；线圈由超导线（`base:cable_t5`）和冷却套（`base:cooling_jacket`）绕制，供同级磁体用；超导线级别与线圈级别的对应未给出 |
| `fields.turbine_tier` | 涡轮外壳配套的等离子涡轮能级 |
| `fields.use` / `fields.source` | 工艺冷却液的用途与来源 |

规则见 `mw_reactor::power_fusion_later`：等级解析、磁体与线圈配对、聚变环磁体同级校验、涡轮外壳配对。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 一圈环需要多少块磁体、环形蓝图：Issue 未给出；`check_ring_magnets` 只校验“非空、同级”。“磁体必须与环同级”是按“同级线圈制成、能级对齐”做的最小假设，需要确认是否允许低级磁体用于高级环。
- 磁体与线圈的合成配方（每块磁体几个线圈、线圈用多少超导线和冷却套、耗时、所需机器）：没有编造，因此没有 `fields.recipes`。
- 工艺冷却液：成分、产量、消耗量由化工篇确定；磁体与反应堆部件的冷却耗量未给出。
- 涡轮外壳的数量与形状：未给出；二、三代涡轮尚无计划。

## 接线时需要的东西

- 方块、物品、流体登记与贴图模型。
- 聚变环控制器成形时需调用 `check_ring_magnets`；环体蓝图与磁体位置由大型结构接线方提供。
- 冷却液管路与耗量需流体接线；本模块没有存档格式。
