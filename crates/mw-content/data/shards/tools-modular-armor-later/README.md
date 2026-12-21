# tools-modular-armor-later 分片

模块化护甲后期内容 33 项：助跳、防火、缓降、水下呼吸四种改装件，整套加成数据条目，4 部位 × 4 材料共 16 种甲片，三种衬里，四种扣件，四种整件护甲，以及钢丝网。规则见 `mw_gear::tools_modular_armor_later`（`mod.rs` 放类型与常量，`piece.rs` 放整件、改装效果与整套加成）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；整件护甲和整套加成不单独定档，为空 |
| `fields.class` | 登记册类别：`gear` |
| `fields.slot` / `fields.slot_only` | 部位（`head`、`chest`、`legs`、`feet`）；`slot_only` 表示改装件只能装在该部位 |
| `fields.plates_per_armor` / `fields.plates_needed` | 一件护甲的甲片份数：头 2、胸 4、腿 3、脚 2 |
| `fields.material` | 甲片材料：`leather`、`bronze`、`steel`、`titanium` |
| `fields.durability` | 衬里决定的耐久：皮 100、布 150、钢丝网 300 |
| `fields.mod_slots` | 每件整件护甲的改装槽数：2 |
| `fields.keeps_when_broken` | 损坏后保留，修复后可用 |
| `fields.auto_step_blocks` / `fields.jump_bonus` / `fields.affects_fall` | 助跳：直接迈上 1 格，不加跳跃高度，不影响坠落 |
| `fields.immune` / `fields.cooldown_s` | 防火：免疫熔岩接触伤害，冷却 5 秒 |
| `fields.fall_damage_percent` | 缓降：坠落伤害按 50% 计 |
| `fields.pieces_required` / `fields.same_tier` / `fields.wear_reduction_percent` / `fields.combat_stat_bonus` | 整套加成：4 件齐全且同档，磨损降低 20%，不叠战斗数值 |
| `fields.trait_count` / `fields.trait` | 扣件每件一个特性；特性内容未给，填 `null` |
| `fields.underwater_extension` | 水下停留延长量，未给，填 `null` |

`provisional: true` 的条目：16 种甲片、3 种衬里、4 种扣件。登记册只给出这些条目的档位范围（甲片与扣件 t0 至 t4、衬里 t0 至 t3），材料对应的具体档位是按材料表同名材料推出的暂定值：皮 0、青铜 2、钢 3、钛 4，布衬里暂定 1，钢丝网 3。

无配方：Issue 没有给出任何配方、耗时或机器，没有 `fields.recipes`。

## 待设计

- 整件护甲的耐久：说明列只写“衬里决定耐久”，没写与甲片数、材料的组合关系。规则里暂以衬里值作耐久上限（`ArmorPiece::max_durability`），需要确认。
- 扣件“每件一个特性”：特性内容和各材料对应关系未给，数据里 `trait` 为 `null`，规则里没有扣件特性。
- 水下呼吸改装件：说明只写“延长水下停留”，延长量未给。
- 防火改装件：冷却从“触发免疫”起算还是从离开熔岩起算未给；规则里按触发免疫起算。
- 缓降改装件：减半的取整方向未给，规则里向下取整。整套加成的 20% 取整方向未给，规则里向上取整。
- 助跳、防火、缓降的部位限制：只有助跳限脚部、水下呼吸限头盔，防火、缓降未限，不限；同一改装件能否重复装未给，不限制。
- 整套加成的“同一档位”：规则里按甲片材料的暂定档位比较。
- 钢丝网与各件的配方、耗时、机器：未给。拉丝编网只有一句“工厂拉丝编网”。
- 损坏后改装效果是否仍生效：未给，由接线方决定。

## 接线时需要的东西

- 物品登记、贴图模型、护甲槽与改装界面；护甲损坏与修复交互。
- 熔岩接触、坠落、行走判定处调用 `Fireproof::absorb`、`fall_damage`、`ArmorMod::Step` 效果；磨损处调用 `wear_with_set_bonus`。
