# bio-greenhouse-array 分片

温室控制器（一、二级）、外壳、种植槽、三种端口、两级气候模块，共 9 项。规则见 `mw_crops::bio_greenhouse_array`，生长与收获沿用 `mw_crops::Greenhouse`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | 作用：`controller`、`shell`、`slot`、`port`、`climate_module` |
| `fields.slots`、`base_power_per_s` | 控制器种植槽数、基础功率（每秒） |
| `fields.max_shift` | 控制器或模块允许的气候平移档数（温度、湿度各自） |
| `fields.shell_tier`、`tier_from` | 外壳等级跟随控制器 |
| `fields.max_plants`、`same_traits`、`power_per_s` | 种植槽株数上限、性状必须相同、有作物时另加功率（每秒） |
| `fields.port`、`accepts`、`emits` | 端口用途与可输入、输出的物类 |
| `fields.water_micro_per_plant_stage` | 每株每阶段用水（微份） |
| `fields.power_per_step_per_s` | 气候模块每档功率（每秒） |

本分片没有“暂定”条目，`provisional` 全为 false。

## 待设计

- 配方（`fields.recipes`）：登记册未给任何方块或模块的合成配方，没有编造。
- 一级控制器的气候平移上限：登记册只写二级“最多两档”与一级“平移一档”，一级上限取 1。
- 能量口的“供电等级与过压隔离”：未给具体电压等级与阈值，只记录 `follows` 标记，规则由供电包接线。
- 外壳围合形状、最小体积、玻璃判定：未给。
- 肥料每份提供的养分与端口吞吐速率：未给，沿用 `Greenhouse` 已有行为。
