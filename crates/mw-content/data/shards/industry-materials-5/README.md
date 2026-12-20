# industry-materials-5：板（27 个 id）

条目均为 `item`，无档位（`tier` 为 `null`）。`fields`：`form`（形态）、`material`（材料键）、`quarters`（一件含有的四分之一份数）、可选 `recipes`（`inputs`、`outputs`、`machine`；`machine` 为 `null` 表示手工合成；耗时 `ms` 登记册未给，未写）。

压板机（`base:press`）1 锭（晶块）压成 1 板（切片），无损。

份额以四分之一份计：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。配方两侧份额相等（粉碎机拆分同样不丢失）。规则实现见 `mw-machine` 的 `industry_materials_5`。

## 待设计

- 塑料、橡胶、树脂板的来源与配方（无对应的锭）。
- 压板机的耗时与功率。
