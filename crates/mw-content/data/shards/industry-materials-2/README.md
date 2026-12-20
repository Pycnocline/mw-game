# industry-materials-2：粉（31 个 id）

条目均为 `item`，无档位（`tier` 为 `null`）。`fields`：`form`（形态）、`material`（材料键）、`quarters`（一件含有的四分之一份数）、可选 `recipes`（`inputs`、`outputs`、`machine`；`machine` 为 `null` 表示手工合成；耗时 `ms` 登记册未给，未写）。

粉碎机（`base:crusher`）把锭、板、齿轮、管粉碎成粉，4 碎粉也可直接合成 1 粉（`machine` 为 `null` 表示手工合成）。1 份 = 4 个四分之一份。粉碎机的比例登记册未给，按“总份额不丢失”推出，条目整体标 `provisional: true`。

份额以四分之一份计：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。配方两侧份额相等（粉碎机拆分同样不丢失）。规则实现见 `mw-machine` 的 `industry_materials_2`。

## 待设计

- 煤、硫、石、黏土、塑料、橡胶、树脂的粉：来源物品（原料或矿石）登记册未给，只写了碎粉合成，未写粉碎配方。
- 粉碎机的耗时与功率。
