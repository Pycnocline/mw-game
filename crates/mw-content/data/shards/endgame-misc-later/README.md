# endgame-misc-later 分片

流体流量闸，共 1 项（kind `fluid`，档位 4）。纯数据，没有新机制逻辑；规则与能量流量闸相同，后者的实现见 `mw_endgame::endgame_cls_structure_later::flow::gate_limit`（#642）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `provisional` | 说明列写“提议”，为 true |
| `fields.class` / `role` | 类别 `fluid`，角色 `flow_gate` |
| `fields.medium` / `placement` | 串在管道上 |
| `fields.limit` | 按红石信号强度线性限定每秒流量 |
| `fields.signal_min` / `signal_max` | 信号范围 0 到 15 |
| `fields.closed_at` / `open_at` | 信号 0 全关，信号 15 全开 |
| `fields.same_rule_as` | 与能量流量闸同规则 |

无 `fields.recipes`：流量闸不是配方产物，说明列没有给出配方。

## 待设计

- 最大通过量（按管道档位的每秒毫升数）：说明列写“与物流类的流量元件同规则”，但登记册里没有找到物流类流量元件的具体数值，`max_per_s` 记 `pending`，不编造。
- 红石信号的来源与接线（管道上的信号输入口）：未给。
- 登记册 kind 为 `fluid`，但实际是一个放进管道里的元件；是否应当登记为方块由接线时决定，本分片只按登记册的 kind。

## 接线时需要

- 方块或流体登记、贴图、管道串接的方块状态。
- 管道网络按 `gate_limit(max_per_s, signal)` 限定每秒流量，最大通过量按管道档位给出。
