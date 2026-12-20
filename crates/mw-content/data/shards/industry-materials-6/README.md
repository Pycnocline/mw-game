# industry-materials-6：杆与线（45 个 id）

条目均为 `item`，无档位（`tier` 为 `null`）。`fields`：`form`（形态）、`material`（材料键）、`quarters`（一件含有的四分之一份数）、可选 `recipes`（`inputs`、`outputs`、`machine`；`machine` 为 `null` 表示手工合成；耗时 `ms` 登记册未给，未写）。

杆 1/2 份：车床（`base:lathe_t1`）1 锭（晶块）车成 2 杆，无损。线 1/2 份：拉丝机（`base:wire_drawer_t1`）1 杆拉成 1 线，无损。杆有 24 种材料（含石英、硅、玻璃），线只有 21 种金属。

份额以四分之一份计：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。配方两侧份额相等（粉碎机拆分同样不丢失）。规则实现见 `mw-machine` 的 `industry_materials_6`。

## 待设计

- 车床与拉丝机的耗时与功率。
- 线的导电参数（导体用，登记册未给数值）。
