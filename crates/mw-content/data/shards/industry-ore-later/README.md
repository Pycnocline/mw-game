# industry-ore-later 分片

组号 `industry-ore-later`，8 个 id，机制在 `crates/mw-machine/src/industry_ore_later.rs`，测试在 `crates/mw-machine/tests/industry_ore_later.rs`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:ore_bauxite` | 资源块，`main_ore_of` 铝，`new` 真（新增）；`distribution` 为 `null` |
| `base:ore_chromium` | 资源块，`raw_for`：不锈钢与高档炉衬，`new` 真；`distribution` 为 `null` |
| `material:aluminum` | 加工档 2，硬度 3，导电，金属，轻型机壳与线缆 |
| `material:titanium` | 加工档 4，硬度 7，不导电，金属，高阶机壳与结构 |
| `base:centrifuge_t2`..`_t4` | `separates`：混合粉或溶液；`ratio` 为声明；`conserves_micro_shares` 真；`process_swap_for`：选矿族与化工族的“分离”换模；一档由生物类登记；`recipes` 为空 |
| `base:grinding_ball` | 耗材，钢制，`batches_per_unit` 40，`missing_stops` 为只停细磨；`provisional` 真 |

## 暂定

`base:grinding_ball` 标 `provisional: true`：登记册写“建议 1 份钢板压成 4 个”，`recipes` 里的压制配方（1 钢板得 4 球）是建议值，压制机器与耗时为 `null`。“每 40 批扣 1 个”没有“暂定”字样，按确定值使用。

## 实现取舍

- 离心机：把一份混合物按声明比例整批拆成组分，各组分之和加零头等于输入，零头保持原样不丢（`separate`）；比例由调用方给出，是混合机比例的逆过程。
- 研磨球：每 40 批 1 个，在每个 40 批窗口的第一批开始时从耗材口取（说明列没写扣在首批还是末批，这里取首批）；粗磨不需要球，缺球只停细磨，且不留半扣状态（`BallCharge`）。

## 已接入运转（暂定值，待平衡）

离心机 2 至 4 档共用工位 `centrifuge_t2`：把混合机的三种混合粉按同一比例整批拆回，原量退回（玻璃配料 4 → 石英粉 3 + 黏土粉 1，硅还原混料 2 → 石英粉 1 + 碳粉 1，硫煤混粉 2 → 硫粉 1 + 煤粉 1），每批 4000 毫秒，功率 2。溶液的拆分未接。

## 待设计（说明列未给出，不编造）

- 铝土矿、铬矿的世界分布（深度、频率、矿根），属世界类登记；两种矿的产出份额与冶炼配方（铝与铬的得率）。
- 铝、钛的冶炼与加工配方（钛的原料矿未列）。
- 离心机各档的拆分比例、耗时、功率、吞吐。
- 钢板压成研磨球的机器 id 与耗时；细磨工艺本身（在选矿族）的批次定义。
- 研磨球的硬度与是否可回收。

## 接线时需要

- 方块登记：`base:ore_bauxite`、`base:ore_chromium` 的方块、贴图、掉落；与世界生成的分布表对接。
- 物品：铝、钛的材料形态物品；`base:grinding_ball` 物品。
- 机器壳：离心机 t2–t4 的机器壳；选矿族细磨结构的耗材口要接 `BallCharge::run_batch`。
- 配方：混合机（`industry-chemistry-later`）与离心机的比例要成对声明。
