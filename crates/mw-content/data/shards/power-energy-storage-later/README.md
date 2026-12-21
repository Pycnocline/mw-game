# power-energy-storage-later 分片

后期储能内容 15 项：结构外壳 5 项（0、1、2、4、6 级）、出力优先级调节器、燃料电池控制器与两代电解质单元、半档与空白阵列单元、一次性电池、充电垫两档。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`structure`、`storage`、`machine`、`tool` |
| `fields.shell_tier` / `fields.gates` | 结构外壳等级及其限制的内容 |
| `fields.capacity_units` | 容量，单位为能量单位 |
| `fields.self_discharge_per_s` | 阵列单元自放电，单位/秒 |
| `fields.min_shell_tier` / `fields.max_shell_tier` | 所需最低外壳等级（空白单元给出 3 至 7 的可用范围） |
| `fields.placeholder` | 空白单元只占位，容量 0 |
| `fields.efficiency_permille` | 电解质单元效率，千分比 |
| `fields.output_per_port_units` | 燃料电池每个发电口输出，单位/秒 |
| `fields.inputs` / `fields.outputs` | 燃料电池的输入与产出 |
| `fields.rechargeable` | 一次性电池不可充电 |
| `fields.rated_units_per_s` | 充电垫额定功率，单位/秒 |
| `fields.default_priority` | 出力优先级默认值，数字小者先出力 |

规则见 `mw_gridstore::power_energy_storage_later`。说明列没有出现“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 配方（输入、耗时、所需机器）：Issue 未给出，没有编造，因此没有 `fields.recipes`。
- 燃料电池：氢、氧的每毫升发电量与消耗比例、产水量未给出；“装得越多输出越高”的具体曲线未给出，现仅按发电口数设上限、按单元个数加权效率。
- 结构外壳“可装的部件”清单：说明只写等级限制。
- 充电垫：一档能同时服务几件装备未给出，现按预算顺序补满；充电垫的并网方式（走能量口还是别的接口）未给出。
- 一次性电池“便宜”的材料成本未给出。

## 接线时需要的东西

- 方块与物品登记（`blocks.json`、物品表）与贴图模型：15 个 id 全部待登记。
- 储能阵列控制器接线需把现有 `Array` 与 `SlotArray` 合并成一个能量池（现有 `Array` 单元表固定为三种，本组未改它）。
- 出力优先级调节器需接分配层：把 `PriorityController::order` 的结果作为电源取电顺序。
- 燃料电池需要流体口接线（氢、氧输入，水输出）与存档编码，本模块尚无存档格式。
- 充电垫需要“站上去”的实体检测与装备栏读取，以及接入电网段的负载登记。
