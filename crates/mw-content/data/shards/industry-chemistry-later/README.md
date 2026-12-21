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

## 已接入运转（暂定值，待平衡）

- 混合机一至二档起、2 至 4 档共用工位 `mixer_t2`：三种粉料混合，每种投入份数之和等于混合粉份数。玻璃配料 = 石英粉 3 + 黏土粉 1 得 4，硅还原混料 = 石英粉 1 + 碳粉 1 得 2，硫煤混粉 = 硫粉 1 + 煤粉 1 得 2；每批 3000 毫秒，功率 1。混合粉是自有命名的新物品，代码在 `crates/mw-content/src/shard_items/mix_recipes.rs`，能耗工时在 `balance.rs`。
- 空分机 2 至 4 档：无输入的流体配方，二档每批 4000 毫秒出氮 780、氧 210 毫升（空气约 78 比 21），三、四档为 2 倍与 4 倍；氮罐 4000、氧罐 2000 毫升按档放大，任一罐放不下一整批就停。新增流体 `nitrogen`（追加在流体表末尾）。
- 浆料（暂定）：混合机另有流体配方，水 1000 毫升加 2 份石英粉（或黏土粉）得 1000 毫升石英浆料（黏土浆料），3000 毫秒；离心机反向拆回水与粉，4000 毫秒。机器有 4000 毫升的输入、输出罐，配方在 `shell_machines.json` 的 `fluid_recipes`（编号段 130000 起）。
- 溶液（暂定）：混合机另有 2 份硫粉加 1000 毫升水得 1000 毫升硫溶液的配方，离心机反向拆回。
- 蒸馏水（暂定）：小型蒸馏釜没有登记 id，借已有的一档蒸馏釜 `still_t1`，配方 `distill_water`：1000 毫升水得 900 毫升蒸馏水，4000 毫秒，蒸发的 100 毫升不入罐（`tests/chem1.rs` 把它列为唯一允许的体积损耗）。
- 燃料油（暂定）：化工控制器配方 `reform_fuel_oil`，900 毫升重油加 100 毫升氢得 1000 毫升燃料油，6000 毫秒（与裂解配方料重叠，须手动选配方）；一二档气体发电机可烧，热值 3600，是轻气 1800 的 2 倍。
- 仍未接：蒸馏水的消费方（冷却回路、机房、洁净车间配方还没引用它）、燃料油改质、溶剂与不锈钢配料。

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
