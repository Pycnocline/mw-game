# industry-materials-4：锭（24 个 id）

条目均为 `item`，无档位（`tier` 为 `null`）。`fields`：`form`（形态）、`material`（材料键）、`quarters`（一件含有的四分之一份数）、可选 `recipes`（`inputs`、`outputs`、`machine`；`machine` 为 `null` 表示手工合成；耗时 `ms` 登记册未给，未写）。

锭 1 份；石英、硅、玻璃为晶块（`base:boule_*`）。

份额以四分之一份计：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。配方两侧份额相等（粉碎机拆分同样不丢失）。规则实现见 `mw-machine` 的 `industry_materials_4`。

## 待设计

- 熔炼配方：输入（矿石、粉）、耗时、炉温与产量，登记册未给，未写配方。
