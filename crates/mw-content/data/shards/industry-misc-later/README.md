# industry-misc-later 分片

组号 `industry-misc-later`，46 个 id（27 条登记），机制在 `crates/mw-machine/src/industry_misc_later/`（`signal`、`lines`、`board`、`grind`、`fluid` 五个模块），测试在 `crates/mw-machine/tests/industry_misc_later.rs`（数据字段）与 `tests/misc_later/`（机制）。数值只取自登记册说明列，说明列没有“暂定/提议”字样，所以无条目标 `provisional`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:signal_switch` | 控制块，`modes` 手动、定时；`timer_period` 为 `null`（周期未给） |
| `base:sensor_stock` | 控制块，读箱子、仓库、储罐；`fires` 高于或低于设定值 |
| `base:industrial_lamp`、`catwalk`、`stripe_floor`、`tier_plaque`、`floor_grate` | 装饰块，`decor_only` 真；灯 `signal_line` 假；步道与格栅 `walkable` 真；格栅 `affects_cleanliness` 假 |
| `base:ore_clay` | 资源块，`depth` 地表浅层，无露头与矿根，`distribution` 为 `null`，`needs_world_registration` 真 |
| `base:ore_uranium` | 资源块，`new` 真，源棒原料，`distribution` 为 `null` |
| `base:foundry_controller_t3`..`_t6` | 结构，`modes` 熔化、合金、铸造，与成型族并列 |
| `base:component_line_controller_t3`..`_t7` | 结构，`makes` 五种组件，`batch_pieces` 4，`saving_percent` 10（对手工装配） |
| `base:line_casing_t1`..`_t7` | 结构，`max_component_tier` 等于档位；低于组件档位不开工 |
| `base:reinforced_glass_t1`..`_t4` | 结构，`glass_positions`：培养罐、洁净车间、束能腔；`supports_port_tier_max` 2、4、6、7 |
| `base:port_signal` | 结构口，`sends` 四种状态，`receives` 开关信号 |
| `base:port_fluid_multi_t1`..`_t4` | 结构口，连分格储罐全部格子，按流体种类选格；`throughput_ml` 为 `null`（吞吐未给） |
| `base:source_shield_plate` | 结构，由铅板与不锈钢板压成，缺格不成形，`radiation_damage` 假 |
| `base:oxygen` | 流体，电解所得，可排空，排空量单列损耗 |
| `base:acid` | 流体，金属精炼与芯片蚀刻 |
| `base:substrate`、`etched_board`、`smd_part` | 物品（组件）：基板由塑料板与铜线压成；蚀刻板由基板加酸，第 2 代起；贴片元件每批 8 个，第 2 代起替代分立元件，旧配方照常可用 |
| `base:scrubber` | 物品（升级），装在排放口，烟尘再处理成碳粉送回仓库 |
| `base:source_rod_depleted` | 物品（耗材），强度 0，可回收铀碎粉，守恒 |
| `base:grindstone` | 档 0 机器，无电手摇，一次一件，产粉与碎粉，损耗返碎粉，只收矿石与锭 |
| `material:uranium` | 加工档 3，硬度 5，不导电，金属 |
| `material:brass` | 加工档 1，硬度 3，导电，合金，线缆接头与端口 |
| `material:resin` | 加工档 0，硬度 1，不导电，聚合物，来自树脂藤 |

## 实现取舍

- 定时开关：从游戏时间 0 起先开后关，周期由调用方给；传感器高于或低于是严格比较，等于设定值不发信号。
- 信号口：四种状态各占一条线，同一时刻只亮一条；收到“关”信号时结构按停机处理。
- 组件线：外壳档位低于组件档位不开工；一批 4 件，材料比手工装配少 10%，向上取整，不会少扣（`batch_cost`）。
- 强化玻璃：一档到 t2，二档到 t4，三档到 t6，四档到 t7（`glass_supports`）。
- 控制板：第 1 代用基板，第 2 代起用蚀刻板；第 2 代起有贴片库存就用贴片，没有则退回分立元件（旧配方照常）。
- 磨盘：一次一件，矿石与锭 4 份得 1 粉，余数为碎粉；板、线及其他形态拒收。
- 衰竭源棒：强度为 0 才可回收，回收量等于原件量，由调用方给出（`recover_depleted`）。
- 多路流体口：存入时沿用分格储罐的“已绑同种流体且放得下，否则第一个空格”规则；取出按格序从所有同种流体格取。

## 待设计（说明列未给出，不编造）

- 定时开关的周期范围；传感器是否带回差；信号线的编码与线数。
- 粘土块、铀矿石的世界分布（深度、频率）；两种矿的产出份额与冶炼配方。
- 铸造族控制器各档的熔化、合金、铸造的配方与耗时，各档差异。
- 组件线五种组件各自的档位、手工装配配方与耗材表，耗时与功率；一档控制器是否存在（说明列写 t3–t7）。
- 强化玻璃的配方；与已有 `base:shell_window` 的升级关系（实现只记 `upgrade_of`）。
- 酸液的来源配方；蚀刻板每块的酸耗与基板数；贴片元件的配方与每块控制板的成本比；“第 2 代”的判定来源。
- 基板的塑料板与铜线用量；净化器的烟尘与碳粉比例及耗时；铀碎粉的回收量；磨盘的矿石份额表。
- 源仓屏蔽板的铅板与不锈钢板用量与蓝图位置；树脂藤的采集周期与树脂得率。
- 多路流体口各档吞吐量；黄铜的铜锌比例与合金炉配方；氧的电解得量与富氧冶炼的具体效果。
- 灯、步道、划线地板、铭牌、格栅的外观与碰撞盒，由接线方定。

## 接线时需要

- 方块登记：本组 36 个方块（含 7 个线外壳、4 个强化玻璃、5 个装饰块、4 个多路口、2 个矿块、4 个铸造族控制器、5 个组件线控制器，另有信号开关、传感器、信号口、屏蔽板、磨盘）的方块、贴图、模型；`assets/packs/default/blocks.json` 登记由接线方做。
- 物品与材料：基板、蚀刻板、贴片元件、净化器、衰竭源棒的物品；铀、黄铜、树脂的材料形态；氧、酸液的流体登记。
- 信号线：开关、传感器、信号口需要接线方的信号网络承载，`signal` 模块只给每个部件的输出值。
- 结构蓝图：铸造族与组件线控制器的蓝图（含 `base:line_casing_*` 与 `base:source_shield_plate` 作外壳）；强化玻璃在培养罐、洁净车间、束能腔蓝图的玻璃位，以 `glass_supports` 校验能量口档位。
- 世界登记：`base:ore_clay`、`base:ore_uranium` 的分布，属世界类登记。
- 储罐：多路口接 `industry_misc::tank::CompartmentTank`，存取走 `MultiPort::store` 与 `take`。
