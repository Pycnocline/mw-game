# bio-cls-dish-later-2 分片

串、夹饼、薄饼、饭、煎豆腐、沙拉、酿、汤、糖点与笋包，共 30 项。规则见 `mw_diet::bio_cls_dish_later_2`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`dish` |
| `fields.role` | `dish` |
| `fields.craft` | 做法：串、夹、薄饼、饭、煎、沙拉、酿、汤、糖点、蒸点 |
| `fields.processes` | 所需工序，按先后排列 |
| `fields.satiety` | 登记册给出的基础饱足值；规则里由食材饱足值与工序数算出，两者必须一致 |
| `fields.groups` | 菜肴类别：`grain`、`produce`、`meat_egg`、`dairy`；空表示不计营养类别（仍计入饮食多样次数） |
| `fields.recipes` | 配方：`inputs`、`outputs` 为 `[物品, 数量]`；`machines` 为各工序对应的手工炊具标识，按工序顺序（电灶 `base:stove_electric_t1` 可代替煮、煎、烤）；`optional_inputs` 为可选配料；`needs_water` 为真表示还要加水 |

`provisional: true` 的条目：无（登记册说明列未标暂定或提议）。

## 待设计

- 每道菜的烹饪耗时：登记册未给，配方里没有 `ms`。
- 每次烹饪的产出份数：登记册未给，配方暂按 1 份记，只表示“一份成品”，不是设计结论。
- 一次烹饪能否按订单批量投料：未给。
- 饱足值之外的增益与保存期限：不在登记册说明列，未写入。
- “加水”的水量与水的来源：登记册只写“加水”，配方用 `needs_water: true` 标记，不写份数；水不计饱足与营养。
- 豆腐的营养类别：登记册说豆腐计入肉蛋类，规则里按肉蛋类处理；现有 `Category::PlantProtein` 不增加营养值，且 `DishData::from_json` 要求 `base:tofu` 记为 `PlantProtein`，两者与登记册的差异待设计确认，本组未改共用代码。
- 蒸笼 `base:cookware_steamer`、冰盒 `base:cookware_icebox` 尚未列入共用的工序表 `PROVIDES`，本组在模块内自带“蒸”“冻”两项供给，接线时由我方合并到共用表。
