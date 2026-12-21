# endgame-cls-fluid 分片

催化液与催化残液各四档、轻质工质气体与高温工质、三种合金熔融、等离子流与等离子凝液、残液罐，共 10 条登记、16 个 id。纯数据，没有机制模块（规则已在 `mw_endgame::catalyst` 与 `mw_endgame::resolver`）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位：催化液与残液 4 到 7，工质与残液罐 5，合金熔融 6 或 7，等离子 7 |
| `provisional` | 全部为 false：说明列没有“暂定”“提议” |
| `fields.class` / `role` | `fluid` 与流体作用 |
| `fields.unit` | 计量单位：催化液与残液以毫升（`ml`）记账，工质以升（`l`）记账 |
| `fields.batch_cost_ml` | 催化液每批消耗：常规 1,000 毫升，汇聚 600 毫升 |
| `fields.batch_output_ml` | 残液每批产出：常规 900，汇聚 570 毫升 |
| `fields.regenerable` / `regenerates_to` / `regen_ratio` / `regen_ml_per_s_per_unit` | 残液可再生为同档催化液，1:1，每台再生槽每秒 100 毫升（催化炉设计 03 与循环 L26） |
| `fields.batch_l` / `batch_return_l` / `loss_l_per_batch` | 轻质工质气体每批 20,000 升；高温工质每批返还 16,000 升，差额 4,000 升单列为工质损耗（循环 L05） |
| `fields.uses` / `cools_to` | 高温工质可发电或冷却，冷却回轻质气体 |
| `fields.ml_per_unit` | 合金熔融：1 份 = 120 毫升（材料表：熔融态 1 微份就是 1 毫升） |
| `fields.made_by` / `condenses_to` / `vaporizes_to` 等 | 等离子流由等离子舱产出，经冷凝器变等离子凝液便于运输，用时汽化回流（循环 L16、L17）；罐内不混装流与凝液 |
| `fields.blocks_new_batch_when_no_space` | 残液罐空间不足时熔炉不开新批 |

## 待设计

- 工质单位：说明列写“升”，而 `mw_endgame::resolver` 里常量叫 `WORKING_FLUID_ML = 20_000`、`RETURN_FLUID_ML = 16_000`，数值相同但单位名是毫升。数据按说明列记 20,000 升与 16,000 升；若 1 升 = 1,000 毫升，代码常量需要换算或改名，由接线时确认，本任务不改已有源文件。
- 催化前体的调配比例与催化液的调配配方：未给（前体归 #598 分片）。
- 等离子流与凝液的冷凝比例、汽化比例、产出量、温度与压力：未给。
- 合金熔融的凝固配方（回到锭的速率、冷却位）：未给，只记 1 份 = 120 毫升。
- 残液罐：登记册把它列为 `fluid/fluid`、档位 t5，说明列写“存放残液”，容量未给（`capacity_ml` 为 `pending`）。它实际是罐类方块，数据按登记册种类写 `fluid`，接线时需要决定登记为方块还是流体存放属性。
- 各流体的颜色、粘度、密度、温度、是否可饮用：未给。

## 接线时需要的东西

- 流体登记：16 个 id，催化液与残液按 `tN` 变体；罐上标明档位，不与其他流体混装（循环 L24）。
- 熔炉每批用量与残液产出直接取 `mw_endgame::catalyst::Mode`，不要重复写数值；数据里的数值只供核对与面板显示。
- 工质每批用量取 `mw_endgame::resolver::{WORKING_FLUID_ML, RETURN_FLUID_ML}`，单位见上。
