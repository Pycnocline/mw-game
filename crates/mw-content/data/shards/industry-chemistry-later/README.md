# industry-chemistry-later 分片

组号 `industry-chemistry-later`，12 个 id，机制在 `crates/mw-machine/src/industry_chemistry_later.rs`，测试在 `crates/mw-machine/tests/industry_chemistry_later.rs`。数值只取自登记册说明列，说明列没有“暂定/提议”字样，所以无条目标 `provisional`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `material:stainless` | 加工档 3，硬度 7，不导电，`alloy` 真，`parts` 为 `null`（配料未给），用途化工容器与管道 |
| `material:sulfur` | 加工档 0，硬度 1，不导电，矿物，形态粉与碎粉，化工原料 |
| `material:rubber` | 加工档 1，硬度 1，不导电，聚合物，线缆绝缘与密封 |
| `base:solvent` | 流体，聚合与洗选的辅助，`chemical_end_product` 真 |
| `base:fuel_oil` | 流体，`source` 重油改质，`feeds` 发电类设备 |
| `base:distilled_water` | 流体，`required_by`：冷却回路、机房、洁净车间；`recipes`：1,000 毫升水得 900 毫升，`losses` 蒸发 100 毫升单列 |
| `base:mixer_t2`..`_t4` | `mode` `declared_ratio`，`accepts` 粉加粉、粉加液，`makes` 浆料或溶液，`lossless` 真，`reversed_by` 离心机 t2–t4，`recipes` 为空 |
| `base:air_separator_t2`..`_t4` | `needs_input_pipe` 假，`stops_when_output_full` 真；`recipes`：无输入（环境空气），产出氮与氧，数量与耗时为 `null` |

## 实现取舍

- 混合机按“声明比例”整批混合，总量等于各组分之和，不损耗；离心机拆回时每个组分原量退回（`Mixture::unmix`）。比例由调用方声明，不在代码里写死。
- 空分机不需要输入，只被两个输出口的余量限制；任一输出口放不下一整批就停，不拆分、不丢弃（`air_batches`）。
- 蒸馏釜按整 1,000 毫升一批；不足一批的余水留在罐里（说明列只写了 1,000 得 900，没写零头）。

## 待设计（说明列未给出，不编造）

- 混合机的各档配方、比例、耗时、功率，以及浆料与溶液的流体或物品 id。
- 空分机每批氮、氧的产量与比例、耗时、功率，各档提速；空气的“环境”条件（高度、封闭空间）。
- 小型蒸馏釜没有登记 id（`recipes` 里 `machine` 为 `null`），其档位、耗时、功率未给。
- 燃料油的改质配方（重油用量、燃料油产量、所需机器）与发电设备的热值。
- 溶剂的来源配方与具体用在哪些聚合、洗选配方。
- 不锈钢的配料（`parts` 为 `null`）与合金炉配方；橡胶、硫的来源配方。

## 接线时需要

- 物品与材料：`material:stainless`、`sulfur`、`rubber` 的物品（粉、锭、板等形态）；`base:solvent`、`fuel_oil`、`distilled_water` 的流体登记（颜色、密度）。
- 机器壳：`base:mixer_t2..t4`、`base:air_separator_t2..t4` 的方块、机器壳与贴图；空分机接线时要给“无取气管、输出口满则停”的状态显示。
- 配方：混合机和空分机的配方表待设计补齐后才能填；蒸馏釜需要先登记机器 id，再把 `recipes` 里的 `machine` 填上。
- 设备接入：`distilled_water` 的消费方（冷却回路、机房、洁净车间）需要在各自配方里引用它。
