# power-energy-storage 分片

储能阵列控制器、阵列单元 3 项、结构外壳 3 项、储能柜 2 项、充电槽、手持电池 3 项、电池组与电容组 3 项，共 16 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`structure`、`storage` |
| `fields.capacity_units` | 容量，单位为能量单位 |
| `fields.self_discharge_per_s` | 阵列单元自放电，单位/秒 |
| `fields.min_shell_tier` | 阵列单元所需最低外壳等级；控制器填可用外壳范围 `min_shell_tier`、`max_shell_tier` |
| `fields.shared_pool` | 控制器下所有单元共用一个能量池 |
| `fields.shell_tier` / `fields.gates` | 结构外壳等级及其限制的内容 |
| `fields.port_width` | 储能柜能量口宽度 |
| `fields.pack` / `fields.used_by` / `fields.count_per_cabinet` | 储能柜配方部件及每台用量 |
| `fields.handheld` | 手持电池 |
| `fields.occupies_port` / `fields.source` | 充电槽不占能量口，电量取自柜内存量 |

规则见 `mw_gridstore::power_energy_storage`，容量与自放电沿用 `mw_gridstore` 已有的阵列与储能柜预设表。说明列没有出现“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 全部条目的配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`；储能柜用的电池组个数只记在部件字段里。
- 储能阵列控制器的档位写“3 至 7”，条目不写单一 `tier`，只记可用外壳范围。
- 一级储能柜（`battery_t1`）不在本组清单内，一级电池组用量取自电池组说明。
- 结构外壳“可装的部件”的具体清单：说明只写等级限制，未列部件。
