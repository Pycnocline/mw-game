# power-steam-boilers-later 分片

蒸汽锅炉后期内容 10 项：手摇发电机、蒸汽罐、取水机、除垢刷、烟囱、中型与大型蒸汽机、液体火箱、泄压阀、日照蒸馏器。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`machine`、`tool`、`decor` |
| `fields.steam_ml_per_unit` / `fields.rated_units_s` | 蒸汽机每换 1 单位用蒸汽毫升数、额定输出（单位/秒）；乏汽不回收 |
| `fields.initial_capacity_ml` | 蒸汽罐初始容量（毫升） |
| `fields.same_spec_as` / `fields.steam_ml_s_at_full_heat` | 液体火箱规格同二级火箱，满热度产汽毫升/秒；热值用统一热值表 |
| `fields.output_units_per_s` / `fields.rate_ml_per_s` | 手摇、取水机、蒸馏器的待定数值，填 `null` |
| `fields.powers_tier` | 手摇发电机供电的能级 |
| `fields.safety_device` | 泄压阀不是安全装置 |
| `fields.runs` / `fields.fuel` | 蒸馏器只在白天工作，不耗燃料 |
| `fields.restores` | 除垢刷恢复的设备 |

规则见 `mw_thermal::power_steam_boilers_later`，一代蒸汽机与锅炉沿用 `mw_thermal::power_steam_boilers`。`provisional` 条目：`water_pump_t0`（速率待定）、`solar_still_t0`（速率待定），相应数值在模块里以参数传入。

## 待设计

- 手摇发电机输出与“短时间”的时长；取水机、日照蒸馏器的速率；泄压阀的放汽速率：均未给出。
- 蒸汽罐与通用储罐 `base:tank` 的关系：Issue 说“见备注”，备注未随 Issue 给出；容量能否扩展未给出。
- 液体火箱的燃料热功率沿用二级火箱（Issue 只写“规格同”），液体燃料按统一热值表换算，数值未再编造。
- 除垢刷的耐久与除垢速度：与日照锅炉（#779 分组）相关，未给出。
- 全部条目的配方：Issue 未给出，没有 `fields.recipes`。
- “白天”按日照曲线一天 1,200,000 毫秒里的前 720,000 毫秒算（与 `mw_thermal::sun_coefficient_permille` 的非零区间一致），需要确认。

## 接线时需要的东西

- 方块、物品登记与贴图模型；烟囱仅为装饰。
- 蒸汽机、蒸汽罐与泄压阀需接流体口与锅炉输出（`Boiler::advance` 的 `steam_room_ml`、`steam_wanted_ml_s`）；本模块没有存档格式，`Engine`、`SteamTank`、`WaterPump` 的零头与存量需编码。
- 取水机需要“贴着水面”的世界判定；手摇发电机需要玩家交互与冷启动路径（供能级 0 缆线与读数牌）。
- 液体火箱需接锅炉的燃料输入口，并按液体燃料种类取热值。
- 蒸馏器需要游戏时间与昼夜判定，输出纯水到流体口。

`base:hand_crank_t0` 已由 `power-hand-crank` 分组登记（方块与接线），本分片不重复收录，避免同一标识出现在两个分片；手摇输出待定的数值仍以 `hand_crank_energy_mu` 的参数传入。
