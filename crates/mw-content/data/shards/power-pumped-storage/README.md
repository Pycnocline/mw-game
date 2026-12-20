# power-pumped-storage 分片

蓄能站控制器、抽水机组与水轮机组（2 级与 4 级大型）、水库水位计，共 6 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，固定 `structure` |
| `fields.role` | 机组角色：`pump` 抽水、`turbine` 发电 |
| `fields.port_cap` | 能量口上限，单位/秒 |
| `fields.efficiency_pct` | 机组效率百分数 |
| `fields.example` | 说明列给出的折算样例：抽水耗 90 存 72，发电取 100 出 90 |
| `fields.records` / `fields.round_trip_displayed` | 控制器记录的量，往返效率可显示 |
| `fields.attach` / `fields.readouts` | 水位计的安装位置与读数 |

规则见 `mw_gridstore::power_pumped_storage`：机组 id 对应 `mw_gridstore::pumped` 的预设机组，蓄能站结算沿用 `Station`。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 全部条目的配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`。
- 水库高差、水量与最大储能的换算系数：说明列未给，规则沿用已有结算实现，未在本分片复述。
- 水位计与控制器界面、贴图：留给接线方。
