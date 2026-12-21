# power-grid-transmission-later 分片

输电后期内容 6 项：线缆支架、线缆分线盒、线路开关、单向阀、线缆钳、创造电源。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`line`、`tool`、`machine` |
| `fields.electrical_effect` | 支架无电气作用 |
| `fields.parallel_same_kind` / `fields.capacity_rule` | 分线盒并排同种线，容量按根数相加；单向阀容量按所连线缆 |
| `fields.control` / `fields.overload_protection` | 线路开关的控制方式；它不是过载保护 |
| `fields.one_way` | 单向阀只允许一个方向通过 |
| `fields.actions` | 线缆钳的动作：拆线、切分电网段 |
| `fields.tier_min` / `fields.tier_max` | 创造电源能级范围 0 至 7（条目 `tier` 记 0） |
| `fields.creative_only` / `fields.craftable` | 仅创造模式、不可合成 |

规则见 `mw_gridstore::power_grid_transmission_later`；线缆容量沿用 `mw_gridstore::cable_capacity`。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 分线盒一格内最多能并排几根、能分出几路支路：Issue 未给出，`junction_capacity` 只要求同级且非空。
- 创造电源的输出范围（是否受能级额定限制）：未给出，输出可调为任意值。
- 线缆钳的耐久、操作耗时，线路开关的信号制式：未给出。
- 全部条目的配方：Issue 未给出；创造电源按说明不可合成，不进生存配方。
- 单向阀“防止储能反向”只实现了方向过滤；与分配层的反向转送检查如何配合需接线方确认。

## 接线时需要的东西

- 方块与物品登记、贴图与模型；线缆外观与连接另有工作线程，本组未碰。
- 线路开关的信号输入需接控制信号线；断开状态需影响电网段的连通性（切分网络段），本模块只给出放行量。
- 线缆钳的拆线与切分交互，创造模式判定，创造电源的能级与输出界面。
- 存档编码：本模块没有存档格式。

## 接线现状

- 线路开关：右键断开或接通，网络立即重建；状态按位置存档（域 `line-states`），单机与联机共用使用钩子。
- 线缆支架、分线盒：当前是不限速的普通线缆节点（七档、81,000），对两侧线缆无电气影响；分线盒“并联容量相加”暂未做。
- 创造电源：恒定出力，右键换零到七档，输出取该档口额定功率（10×3^档，默认四档 810）；仅创造模式限制未做。
- 单向阀：已接（求解器有向链路 `LinkKind::Diode`，方块 `grid_diode` 是不带节点的阀块，默认朝正轴一侧放行，右键翻转，状态存档域 `line-states`）。线缆钳：未接（缺手持物品使用钩子，见 Issue #1766）。
