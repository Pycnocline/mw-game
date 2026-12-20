# bio-creature-yield 分片

野生家畜与三种圈养家畜、饲槽、围栏、饲料机与收集器、生物模拟舱与生物档案、采样针，以及草料、绒毛、骨片、丝线、草垛，共 18 项。规则见 `mw_husbandry::bio_creature_yield`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 登记册类别与条目作用 |
| `fields.cycle_ms` | 家畜或模拟舱的周期，毫秒 |
| `fields.feed` | 每周期饲料：`item` 为物品，`micro` 为微份（1 份 = 120 微份）；`item_is_class` 表示 `item` 是类名而非物品标识 |
| `fields.product` | 每周期产物：`milli` 为千分件（1000 即 1 件） |
| `fields.cells_per_adult` | 围栏内每只成年个体占用的地面格数 |
| `fields.power_per_s` | 模拟舱功率，每秒 |
| `fields.becomes`、`fields.wild_source` | 野生家畜与其圈养后个体的对应 |
| `fields.recipes` | 配方：`inputs` 为 `[物品, 数量]`，`unit: quarter` 表示数量以 1/4 份计，`ms` 为周期毫秒 |

`provisional: true` 的条目：无（登记册说明列未标暂定或提议；草料标“补充项”）。

## 待设计

- 谷物的物品标识：登记册没有谷物条目，羽禽饲料暂以类名 `grain` 记。
- 家畜的怀胎与幼年时长、淘汰产物：未给，规则的动物定义由调用方传入。
- 骨片、丝线的掉落表与各生物档案的种类：数据里只写“按档案掉落表”，数量未给。
- 饲料机补料的速率与半径、产物收集器的速率与接口：未给。
- 采样针的耐久、取得档案的耗时与冷却：未给。
- 草料与草垛的压缩比、割草与作物茎秆折算草料的数量：未给。
- 野生家畜的出现区域与群规模：未给。
