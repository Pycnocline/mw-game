# industry-materials-3：碎粉（30 个 id）

条目均为 `item`，无档位（`tier` 为 `null`）。`fields`：`form`（形态）、`material`（材料键）、`quarters`（一件含有的四分之一份数）、可选 `recipes`（`inputs`、`outputs`、`machine`；`machine` 为 `null` 表示手工合成；耗时 `ms` 登记册未给，未写）。

碎粉 1/4 份。杆、线（各 1/2 份）经粉碎机得 2 碎粉；4 碎粉合成 1 粉的配方写在对应的粉条目里。手工损耗与选矿副产的返还没有数值，未写配方。粉碎机比例按“总份额不丢失”推出，条目标 `provisional: true`。

份额以四分之一份计：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。配方两侧份额相等（粉碎机拆分同样不丢失）。规则实现见 `mw-machine` 的 `industry_materials_3`。

## 待设计

- 手工损耗、选矿副产各返还多少碎粉。
- 煤、硫、石、黏土、塑料、橡胶、树脂的碎粉来源（无杆、线形态，未写配方）。
- 粉碎机的耗时与功率。
- 碎晶（`base:fines_silicon`）属另一分组。
