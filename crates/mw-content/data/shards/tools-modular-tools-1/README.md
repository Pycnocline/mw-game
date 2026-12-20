# tools-modular-tools-1 分片

木、燧石、骨、青铜、钢五种工具材料声明，共 5 项。规则见 `mw_gear::tools_modular_tools_1`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 工艺档位（t0 至 t3） |
| `fields.class` | 登记册类别：`gear` |
| `fields.hardness` | 硬度等级 |
| `fields.efficiency` | 效率（每秒破坏量），说明列没给的不写 |
| `fields.durability` | 基础耐久，说明列没给的不写 |
| `fields.handle_coef` | 握柄耐久系数（百分比） |
| `fields.handle_allowed` | 为 false 表示不可做握柄（燧石） |
| `fields.binding_bonus` | 箍件固定耐久加值 |
| `fields.traits` | 特性键名：`sharp`、`light`、`conductive`、`tough`；木无特性，为空表 |
| `fields.hand_formed` | 手工成形（骨） |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。无配方。

## 待设计

- 骨：说明列只给硬度 1、手工成形、特性轻巧，没给效率、耐久、握柄系数、箍件加值，数据里不写。现有材料表 `crates/mw-gear/data/materials.json` 里有骨的效率 3、耐久 100、握柄 90，来源不是登记册，需要确认。
- 木、燧石的箍件加值，以及燧石的握柄之外的限制：说明列未给，不写。
- 各材料的获取方式、配方、手工成形的操作：未给。
- 特性“锋利”“轻巧”“导热”“坚韧”的具体效果：属 `tool-material-traits`，不在本组。
