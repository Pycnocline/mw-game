# power-fission-core 分片

裂变堆芯 6 项：堆芯控制器、燃料棒、慢化块、散热片、堆壳、乏燃料棒。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | `controller`、`rod`、`moderator`、`sink`、`casing`、`spent` |
| `fields.grid_rows`、`grid_cols`、`port_level`、`shell_capacity_heat` | 控制器与堆壳：格子行列数、发电口能级、堆壳容量（热） |
| `fields.base_power`、`base_heat`、`full_power_seconds` | 燃料棒基础发电（单位/秒）、发热（热/秒）、满功率可运行秒数 |
| `fields.adjacent_rod_power_bonus_pct`、`heat` | 慢化块：相邻燃料棒发电加成百分比，自身发热 |
| `fields.absorb_heat_per_s`、`wear` | 散热片每秒最多吸热，是否耗损 |
| `fields.heat_accumulates_here` | 热量累计在堆壳上 |
| `fields.stays_in_cell`、`reprocess` | 乏燃料棒耗尽后留在格子里，再处理交化工篇 |
| `fields.recipes` | 燃料棒满功率运行 7,200 秒（`ms: 7200000`）后变为乏燃料棒，`power_per_s` 为基础发电 |

规则见 `mw_reactor::power_fission_core`；逐毫秒推进、降功率与停堆沿用 `mw_reactor::fission`。

## 暂定

没有条目标 `provisional`：Issue 说明列没有“暂定”或“提议”的数值。设计文档 `docs/design/power/fission-core.md` 状态为提案；说明列之外的耦合、降功率与停堆阈值只在既有 `fission` 模块里，本分片不重复登记。

## 待设计

- 燃料棒、慢化块、散热片、堆壳的合成配方：Issue 未给出。
- 乏燃料棒的再处理产物与配方：交化工篇，没有编造。
- 燃料棒的装料（新棒从哪里来）：Issue 只给出耗尽后的去向，装料配方未给数值。
- 堆壳的蓝图（外壳格与端口位置）：属于方块登记与蓝图数据，不在本分片。
