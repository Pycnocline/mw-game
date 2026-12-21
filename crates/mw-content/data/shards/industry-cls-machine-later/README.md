# industry-cls-machine-later 分片

组号 `industry-cls-machine-later`，28 个 id（7 种机器），机制在 `crates/mw-machine/src/industry_cls_machine_later.rs`，测试在 `crates/mw-machine/tests/industry_cls_machine_later.rs`。数值只取自登记册说明列，说明列没有“暂定/提议”字样，所以无条目标 `provisional`。

## 字段表

全部条目为 `block`，`class` 为 `machine`，`tier` 即档位。

| 条目 | 档位 | 字段 |
| --- | --- | --- |
| `base:alloyer_t1`..`_t5` | 1–5 | `inputs` 粉或锭，`parts_min` 2、`parts_max` 3，`lossless`，`output` 合金；`workbench_alternative`：手工混粉可在工作台完成 |
| `base:melter_t2`..`_t5` | 2–5 | 任一可熔形态，熔成同量熔融流体（`same_amount`） |
| `base:caster_t2`..`_t5` | 2–5 | 熔融流体铸成锭、板、杆、齿轮、管，`lossless` |
| `base:electrolyzer_t1`..`_t4` | 1–4 | 水得氢与氧，`volume` 为 `declared_conversion`，`recipes` 为空 |
| `base:recycler_t2`..`_t5` | 2–5 | 返还粉与碎粉，返还量 = 配方微份 − 声明的拆解损耗 |
| `base:pump_rig_t1`..`_t3` | 1–3 | 放在油田块上，固定序列抽原油，速率分三级（`rate_levels`），规则同钻机 |
| `base:water_pump_t1`..`_t4` | 1–4 | 水源块出水；无水源块不工作；供洗选、冷却与电解 |

## 实现取舍

- 份额沿用 `industry_materials_1` 的四分之一份单位：粉、锭、板 4，杆、线 2，碎粉 1，齿轮 12，管 8。
- 合金炉：两三种原料按声明比例整批混合，投入份额等于产出份额，不凑整批则不开工（`alloy`）；比例由调用方给出。
- 熔化机：熔融流体量等于原件的份额（`melt`）。铸造机：按目标形态份额整除，余量留在罐里不丢（`cast`），只能铸五种形态，线、粉、碎粉不能铸。
- 电解槽：氢氧体积换算说明列写“按声明换算”，没有给数；由调用方给 `Split`，任一气口放不下一整批就停（`electrolyze`）。
- 回收机：每种材料返还 `配方份额 − 损耗`，4 份为粉、余数为碎粉；损耗单列，损耗超过配方份额则拒绝（`recycle`）。
- 抽油机与抽水机：抽油机放在油田块上，沿油田的固定序列一批一批抽，到末尾从头再来，不在油田块上不前进（`PumpCursor`）；抽水机无水源块不工作，不超过罐的余量（`pump_water`）。

## 待设计（说明列未给出，不编造）

- 合金炉各合金的投入比例（焊料、琥珀金、镍铬、黄铜、青铜等）；各档提速。
- 熔融流体的体积单位与流体 id（实现用份额，没有毫升换算）；熔化机对温度与耗能的要求，是否需要炉温。
- 电解槽水与氢、氧的体积换算比例，耗时与功率。
- 回收机的拆解损耗数值与各配方的微份表；哪些成品允许拆解。
- 抽油机三级速率、油田的固定序列内容与油田块 id，以及“规则同钻机”中钻机的逐层计时如何套用到抽油。
- 抽水机各档出水量；“水源块”如何判定（单格源或无限水）。
- 各机器的耗时与功率。

## 接线时需要

- 方块与机器壳：28 个机器的方块登记、贴图、模型、界面；机器壳需要读 `ClsMachine::block_id` 的档位范围。
- 世界配合：油田块（抽油机的 `requires_block`）与水源块的识别，由世界或方块登记提供。
- 物品形态：铸造机和合金炉的产物要用 `industry_materials_1::Form` 对应的物品；熔融流体需要一个流体登记（每种材料一种熔融态）。
- 管线：电解槽的氢、氧出口接 `base:hydrogen`、`base:oxygen`；抽油机出 `base:crude_oil`、抽水机出 `base:water`。
