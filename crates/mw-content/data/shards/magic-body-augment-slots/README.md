# magic-body-augment-slots 分片

改装舱、四个改装项目、护符位、三种护符与研究项，共 10 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类：`machine`、`rule`、`gear` |
| `fields.slots` | 改装舱的槽数，或改装项目占用的槽数 |
| `fields.multiblock` | 改装舱是多格结构 |
| `fields.kind`、`refund` | 改装项目属便利项；`half_cost` 表示卸下返还一半成本 |
| `fields.count`、`independent_of_gear`、`unique_kind` | 护符位个数、独立于装备、同种不可重复 |
| `fields.capacity`、`single_kind`、`drawn_first_by` | 谐囊护符容量（谐）、只装一种、优先从中取用的设备 |
| `fields.shows`、`energy_cost` | 感应护符显示的内容与耗能 |
| `fields.radius`、`toggle` | 吸附护符范围（格）与可在界面关闭 |
| `fields.unlocks` | 研究项解锁的内容 id |

规则见 `mw_gear::magic_body_augment_slots`。

## 暂定

护符位、三种护符的说明列标“提议”，标 `provisional: true`。研究项：护符只写了“数据标识”，不标。

## 待设计

- 改装项目的成本（物品与数量）：说明列只写“返还一半”，没给成本，规则由调用方传入成本；返还向下取整是规则的选择。
- 改装项目各自的效果数值（夜视亮度、高跳高度、耐热上限、负重增量）：没给，没有编造。
- 同一改装项目能否重复装：没写，规则不禁止，只受槽数限制。
- 改装舱的多格形状与合成配方：没给。
- 谐囊护符装哪种谐质：规则里谐质种类由调用方给键，不限定。
- 吸附范围“3 格”的距离算法：规则取各轴最大距离不超过 3。
- 护符的合成配方：没给，没有 `recipes`。
