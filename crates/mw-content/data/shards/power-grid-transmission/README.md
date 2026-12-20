# power-grid-transmission 分片

变压器 7 项（1→0 至 7→6）、绝缘层、冷却套、超导线芯、电网扫描仪，共 11 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`line`（变压器）、`component`（线缆部件）、`tool`（扫描仪） |
| `fields.tier` / `fields.high_tier` / `fields.low_tier` | 变压器档位、高侧与低侧能级（低侧 = 高侧 − 1） |
| `fields.high_width` / `fields.low_width` | 高侧宽 1、低侧宽 4 |
| `fields.capacity_basis` | 容量按高侧额定功率，两个方向相同 |
| `fields.bidirectional` / `fields.lossless` | 双向、无损 |
| `fields.note` | 部件用途说明 |
| `fields.readouts` | 扫描仪显示的读数：线缆已用/容量、电网段能级、瓶颈位置 |

规则见 `mw_gridstore::power_grid_transmission`。变压器容量取自 `transformer_capacity`（高侧额定功率），扫描仪的瓶颈位置取负载率最高的线缆，并列取靠前者。

## 待设计

- 变压器、绝缘层、冷却套、超导线芯的配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`。
- 绝缘层、冷却套、超导线芯与线缆的合成关系：Issue 只给出用途，未给数值。
- 扫描仪“瓶颈位置”的判定口径：说明列只写“显示瓶颈位置”，当前按负载率最高实现，待设计确认。
- 扫描视图界面与贴图：留给接线方。
