# power-kinetic-renewables 分片

风机机舱、两种水轮、地热井与三种风机叶片，共 7 项。数值均取自登记册说明列，没有暂定项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.tier_range` | 风机机舱 | 输出能级范围，随所装叶片 |
| `fields.blades` | 风机机舱 | 可装的叶片 id |
| `fields.per_cell_milli_units_s` | 水轮 | 每格流水出力，毫单位/秒 |
| `fields.rated_units_s` | 水轮、叶片 | 额定出力，单位/秒；水轮为 9 格流水之和 |
| `fields.max_cells` | 水轮 | 计入出力的流水格数上限 |
| `fields.output_units_s` | 地热井 | 固定输出，单位/秒 |
| `fields.max_per_source` | 地热井 | 每处热源最多的井数 |
| `fields.needs` | 地热井 | 建造前提 |
| `fields.component` | 叶片 | 组件类别 |
| `fields.clearance_radius` | 叶片 | 要求的空域半径，方块 |

规则见 `mw_thermal::power_kinetic_renewables`，出力换算复用 `wind`、`water`、`geothermal` 的现有函数。

## 待设计

- 风机的高度、遮挡与天气系数：沿用 `wind_output_cu` 现有取值，登记册只写“高度、遮挡和天气决定出力”，没有数值，本分片不含。
- 空域球内实心占比如何由半径换算：未给出，接口由调用方传入占比。
- 风机机舱的方块能级（0 至 2）与叶片能级的对应由规则表给出，机舱本身没有单独数值。
- 热源区的世界生成与判定：属于世界生成，未给出。
- 各条目的合成配方：未给出，没有 `fields.recipes`。
