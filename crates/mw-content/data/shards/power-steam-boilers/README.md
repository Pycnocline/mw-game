# power-steam-boilers 分片

蒸汽机、小锅炉、砖砌锅炉控制器、锅炉火箱、锅炉水箱与蒸汽，共 6 项。数值均取自登记册说明列，没有暂定项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.steam_ml_per_unit` | 蒸汽机 | 每换 1 单位消耗的蒸汽毫升数 |
| `fields.rated_units_s` | 蒸汽机 | 额定输出，单位/秒 |
| `fields.rated_steam_ml_s` | 小锅炉 | 额定产汽，毫升/秒 |
| `fields.efficiency_pct` | 锅炉 | 燃料热量转蒸汽的效率，百分比 |
| `fields.warmup_s` | 小锅炉 | 冷态升到满热度所需秒数 |
| `fields.boxes` | 小锅炉 | 火箱数，单方块为 1 |
| `fields.boxes_min`、`fields.boxes_max` | 砖砌锅炉控制器 | 火箱数范围 |
| `fields.steam_ml_s_at_full_heat` | 火箱 | 每块满热度产汽，毫升/秒 |
| `fields.fuel_heat_power` | 火箱 | 燃料热功率，毫热/毫秒（每块） |
| `fields.count_equals` | 水箱 | 数量必须与哪个方块相等 |
| `fields.unit` | 蒸汽 | 计量单位，毫升 |

规则见 `mw_thermal::power_steam_boilers`，运行沿用 `boiler::Boiler` 与 `boiler::SteamEngine`。

## 待设计

- 砖砌锅炉的升温时间：登记册只给小锅炉的 100 秒，大型锅炉沿用同一升温斜率，没有单独数值。
- 火箱、水箱的容量与结构尺寸：未给出。
- 燃料热功率 40 的单位说明：登记册没有写，按现有 `boiler` 实现的毫热/毫秒记录，需设计方确认。
- 各条目的合成配方：未给出，没有 `fields.recipes`。
