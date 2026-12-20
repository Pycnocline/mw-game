# power-readme 分片

宽 1 的能量口 7 项，1 至 7 级。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 方块类别，固定 `structure` |
| `fields.tier` | 能量口能级，与条目 `tier` 相同 |
| `fields.width` | 能量口宽度，本组为 1 |
| `fields.max_segments` | 最多连接的电网段数，本组为 1 |
| `fields.limit_formula` | 输送上限的算式：该级额定功率乘以宽度 |

规则见 `mw_power::power_readme`：输送上限 = `rated_power(tier)` × 宽度，只连一个电网段。额定功率为 10 单位/秒起每级乘 3，取自 `mw_power::rated_power`。

## 待设计

- 能量口的配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`。
- 能量口的贴图、模型与方块登记：留给接线方。
