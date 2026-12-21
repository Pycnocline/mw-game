# tools-tool-material-traits-later 分片

工具材料后期内容 12 项：铁、镍钢、钛、钨四种材料声明，剑与矛两种近战形状，训练木桩，以及坚韧、轻巧、导热、自愈、锋利五条特性数据条目。规则见 `mw_gear::tools_tool_material_traits_later`（`mod.rs` 放特性、材料声明与武器，`effects.rs` 放特性效果，`dummy.rs` 放训练木桩）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；特性与剑、矛不单独定档（剑、矛为 `tier_min` 至 `tier_max`，即 t0 至 t5） |
| `fields.class` | 登记册类别：`gear`；训练木桩为方块 |
| `fields.hardness` / `fields.hardness_rule` | 材料硬度等级；钨取档位与 4 的较小值 |
| `fields.traits` | 材料特性键名：`keen`（锋利）、`regen`（自愈）、`tough`（坚韧）；铁无特性。材料表 `crates/mw-gear/data/materials.json` 里沿用 `sharp`、`self_heal`，由 `Trait::from_material_key` 对应 |
| `fields.same_tier_as` / `fields.price_vs_bronze` | 铁与青铜同档，价格更低（只给方向，无数值） |
| `fields.durability_vs_steel` / `fields.efficiency_vs_steel` / `fields.durability_rank` | 镍钢相对钢耐久高、效率低；钨耐久最高（只给方向，无数值） |
| `fields.melee` / `fields.keen_adds_damage` / `fields.base_damage` | 剑、矛占近战位，锋利加伤害；基础伤害未给（`null`） |
| `fields.extra_reach` | 矛的打击范围比剑多出超过半格 |
| `fields.shows` / `fields.takes_damage` / `fields.retaliates` | 训练木桩显示每次伤害与每秒伤害，不掉血不反击 |
| `fields.every_uses` / `fields.charged_uses` | 坚韧：每 4 次耗耐久只扣 3 次 |
| `fields.efficiency_bonus` | 轻巧：效率 +1 |
| `fields.ore_drops_smelted` | 导热：矿石直接掉落熔炼产物 |
| `fields.interval_s` / `fields.restore` | 自愈：每 60 秒回 1 点 |
| `fields.attack_bonus` | 锋利：攻击 +2 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。无配方：Issue 没给配方、耗时与机器。

## 待设计

- 四种材料的效率、耐久、握柄系数、箍件加值、价格的具体数值：说明列只给硬度、特性与方向（铁价格低、镍钢高耐久低效率、钨耐久最高）。材料表里已有这些材料的数值，来源不是登记册，需要确认；规则里的 `check_table` 只核对档位、硬度、特性与方向，不核对具体数。
- 剑与矛的基础伤害、出手间隔、各形状刃部的尺寸：说明只写“锋利加伤害”“多半格”，规则里基础伤害以参数传入，矛范围只定“超过半格”。
- 坚韧哪一次免扣：说明只写“每 4 次只扣 3 次”，规则里取每 4 次的最后一次。
- 导热：矿石与熔炼产物的对应表未给，`ore_drop` 由调用方传入产物。
- 自愈：已损坏的工具是否继续自愈未给；规则里只要还有磨损就回复，满耐久时不积攒计时。
- 训练木桩：每秒伤害按最近 1 秒内的命中总和计；改装效果、材料、特性对比的界面未给。
- 轻巧、坚韧等特性叠加（同一工具多件部件同特性）：未给。

## 接线时需要的东西

- 材料与方块（训练木桩）登记、贴图模型、木桩伤害显示界面。
- 挖掘处调用 `ToughCounter::spend`、`efficiency_with`、`ore_drop`；战斗处调用 `attack_with`；工具每帧调用 `RegenClock::advance`。
