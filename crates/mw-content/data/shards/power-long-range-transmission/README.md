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
- 世界接线（已做）：母线、中继塔、端站、远程输电站在 `mw-machine` 的 `cables/bus*.rs` 接进电网，登记数据在 `power_shard.json` 的 `bus` 段。
  - 母线块只与母线块相连。普通母线块只能直线，转向和分支要放中继塔；两座中继塔之间（或端点之间）连续的普通母线最多 64 块，超出整段断开。
  - 端站贴着一块电缆和一块母线：电缆侧网段能级必须等于端站能级，上限为该级额定功率乘 4。电缆侧没有电源时，网段取端站的能级，所以纯用电基地也能直接挂在母线上。
  - 远程输电站贴一块电缆（或直接贴发电机、机器），两站配对（存档域 `remote-links`）：右键一座再右键另一座配对，右键已配对的站拆开，再点同一座取消选择（`mw-factory-host` 的 `remote_use.rs`，单机与联机共用“使用方块”钩子）。链路双向容量 10,000，两端网段能级必须一致，一端无能级时取对端的。每个配对端按游戏时间固定自耗 200（作为用电负载进入同一次分配）。区块卸载不影响结算。
  - 端站也可以直接贴发电机或机器；机器窗口会写“远程链路容量不足”“母线端站容量不足”。
  - 暂未做：解锁能级的科技限制；配对时没有屏幕提示（只能看机器是否有电）。
