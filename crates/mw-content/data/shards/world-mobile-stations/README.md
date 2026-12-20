# world-mobile-stations 分片

组号 `world-mobile-stations`，16 个 id，机制在 `crates/mw-oredist/src/world_mobile_stations.rs`，测试在 `crates/mw-oredist/tests/world_mobile_stations.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:station_core` | `tier` 5；`saves` 轨道位置、设备批次、库存 |
| `base:station_hull` | `mass` 1：每块计 1 点质量 |
| `base:station_thruster_t5`、`_t6`、`_t7` | `tier` 5/6/7；`thrust` 10；总推力不低于质量的 1/50 才能起航 |
| `base:station_fuel_tank`、`base:item_station_fuel` | 每航段燃料 ⌈质量 ÷ 20⌉ |
| `base:station_dock` | 接收货舱；航行中货物计为在途 |
| `base:station_shuttle`、`base:vehicle_shuttle` | 轨道站与地表往返；梭单程燃料 20 |
| `base:station_thrust_gauge` | 显示“还差多少推力” |
| `base:mat_thruster_alloy` | 推进单元的耐热材料（仅用途） |
| `base:deco_station_panel`、`trim`、`vent`、`lamp` | 外观件，`part` 为部位 |

无条目标 `provisional`：说明列没有“暂定/提议”字样。

## 待设计（说明列未给出，不编造）

- 三档推进单元的推力差异：说明列只给“每个推力 10”，数据与实现对三档同取 10。
- 除站体方块外其他方块（核心、油箱、对接口等）是否计质量；实现只计站体方块。
- 航段的长度、航行耗时、轨道位置如何前进，燃料箱容量。
- 站用燃料与往返梭燃料是否同一种物品。
- 推进合金的配方与用量；往返梭载具与物品的关系、载员数。
- 装饰件无数值。
