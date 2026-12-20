# power-long-range-transmission 分片

宽 2 与宽 4 的能量口（1 至 7 级，共 14 项）、母线 3 项、母线端站 7 项、母线中继塔 3 项、远程输电站，共 28 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`structure`（能量口）、`line`（母线、端站、中继塔、远程输电站） |
| `fields.tier` / `fields.width` / `fields.max_segments` | 能量口能级、宽度、最多连接的电网段数 |
| `fields.limit_formula` | 输送上限的算式：该级额定功率乘以宽度 |
| `fields.level` / `fields.capacity` / `fields.tiered` | 母线与中继塔的级别 1 至 3、母线容量、母线不分能级 |
| `fields.access` | 一级母线只能经端站接入 |
| `fields.segment_tier` / `fields.segment_width` / `fields.segment_limit_formula` / `fields.transforms` | 端站接段一侧的能级、宽 4 上限算式、兼做变压 |
| `fields.max_span` / `fields.turn_and_branch` | 中继塔每段最长 64 格，塔处可转向和分支 |
| `fields.paired` / `fields.upkeep_per_end_per_s` | 远程输电站成对使用，每端固定自耗 200 单位/秒，容量 10,000，双向 |

规则见 `mw_gridstore::power_long_range_transmission`，容量与结算沿用 `mw_gridstore` 已有的母线、端站与远程输电表。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 全部条目的配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`。
- 二级、三级母线中继塔说明为“同上，二级/三级”，按每段最长 64 格登记，未另给数值。
- 二级、三级母线只写了容量，未写是否也只能经端站接入，数据里只对一级母线标 `access`。
- 母线与端站的接入、转向、分支的世界摆放规则：属于世界接线，留给接线方。
