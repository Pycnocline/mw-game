# magic-enchantment-overcharge 分片

超限台、进阶模块研究项、工具模块（速度、范围、耐久节省、丰采、自熔、精取、谐修）、超限成本、
空白模块与护甲模块，共 17 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类：`rule`、`component` |
| `fields.normal_cap`、`max_over_levels`、`overchargeable` | 普通上限级数；可超限的最多级数；是否可超限 |
| `fields.cost`、`refund`、`tool_over_total` | 超限成本（刚、炽）；拆下返还一半；每工具超限合计上限 |
| `fields.every`、`extra`、`deterministic` | 丰采：每几次采掘、额外份数、确定性 |
| `fields.extra_wear`、`fuel` | 自熔与精取每次多耗的耐久；自熔不耗燃料 |
| `fields.period_ms`、`restores`、`needs_in_pack` | 谐修周期、每周期修复点数、背包需有的物品 |
| `fields.per_piece`、`piece` | 护甲模块位每件个数；护甲模块专用部位 |
| `fields.effect`、`breath_multiplier`、`walk_speed_pct` | 缓冲、水行、疾行的效果 |
| `fields.unlocks`、`holds`、`made_by`、`becomes` | 研究项解锁内容；模块位放什么；空白模块的制法与去向 |

规则见 `mw_gear::magic_enchantment_overcharge`。

## 暂定

自熔、精取、谐修与三个护甲模块的说明列标“提议”，标 `provisional: true`。

## 待设计

- 超限成本是按级单独付还是累计：规则把一级、二级当作各自要付的成本（到二级共付 16 + 32）。
- 超限一级拆下是否返还：说明列只在二级写了“返还一半”，一级返回 `None`。
- 速度、范围、耐久节省、丰采每一级的具体效果；丰采的“级”如何影响每 4 次的节奏：没给，没有编造。
- 丰采超限后的上限：说明列写“可超限”，规则按单个至多 2 级处理。
- 自熔、精取、谐修的普通上限与可否超限：没给，规则不给它们设等级。
- 工具模块位个数：说明列只写“工具上放模块的位置”，没给个数。
- 空白模块的压机配方、各模块的合成配方：没给，没有 `recipes`。
- 谐修背包条件里的“谐导棒”在数据里用标签 `resonance_rod`，等对应条目登记后改为正式 id。
- 疾行 +10% 对步行速度向下取整。
