# power-fuel-generators 分片

燃料发电机 3 台与燃料 6 种，共 9 项。数值均取自登记册说明列，没有暂定项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.max_out` | 发电机 | 输出上限，单位/秒 |
| `fields.max_out_per_port` | 大型燃烧室控制器 | 每个发电口的输出上限，单位/秒 |
| `fields.efficiency_pct` | 发电设备 | 热能转电能效率，整数百分比 |
| `fields.accepts` | 发电设备 | 可接受的燃料类别：`solid`、`liquid`、`gas` |
| `fields.ports` | 发电机 | 发电口数，单体设备为 1 |
| `fields.burn` | 燃料 | 燃料类别 |
| `fields.heat` | 燃料 | 每份热值，固体按 1 件，流体按 100 毫升 |
| `fields.per` | 燃料 | 热值的计量单位：`item` 或 `100ml` |

规则见 `mw_thermal::power_fuel_generators`，运行规则复用 `generator` 与 `fuel` 的预设。固体燃料不被这三类设备接受，由锅炉等设备使用。

## 待设计

- 大型燃烧室控制器的发电口数量与结构尺寸：Issue 未给出，没有编造，也没有 `ports` 字段。
- 焦炭的“焦炉另出焦油”：焦炉配方（输入、输出、耗时）未给出，没有 `fields.recipes`。
- 木柴、焦炭、植物油、精制燃料、可燃气、高能燃料的产出配方：未给出。
- 各设备的合成配方：未给出。
