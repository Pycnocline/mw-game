# bio-garden-and-dishes-2 分片

炖菜、煎菜与基础饼，共 30 项。规则见 `mw_diet::bio_garden_and_dishes_2`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`dish` |
| `fields.role` | `dish` |
| `fields.craft` | 做法：炖、煎、饼、饮、酱 |
| `fields.processes` | 所需工序，按先后排列 |
| `fields.satiety` | 登记册给出的基础饱足值；规则里由食材饱足值与工序数算出，两者必须一致 |
| `fields.groups` | 菜肴类别：`grain`、`produce`、`meat_egg`、`dairy` |
| `fields.recipes` | 配方：`inputs`、`outputs` 为 `[物品, 数量]`；`machines` 为各工序对应的手工炊具标识，按工序顺序（电灶 `base:stove_electric_t1` 可代替煮、煎、烤） |

`provisional: true` 的条目：无（登记册说明列未标暂定或提议）。

## 待设计

- 每道菜的烹饪耗时：登记册未给，配方里没有 `ms`。
- 每次烹饪的产出份数：登记册未给，配方暂按 1 份记，只表示“一份成品”，不是设计结论。
- 一次烹饪能否按订单批量投料：未给。
- 饱足值之外的增益与保存期限：不在登记册说明列，未写入。
