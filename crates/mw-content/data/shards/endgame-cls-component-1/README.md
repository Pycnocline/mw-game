# endgame-cls-component-1 分片

催化前体四档、再生补料、星核燃料、星际微粒、星熔合金、催化合金、原初合金（各 8 种固体形态）与耐星陶瓷粉、锭，共 33 项（展开 33 个 id）。规则见 `mw_endgame::endgame_cls_component_1`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位，催化前体 4 到 7，催化合金与耐星陶瓷 6，其余 7 |
| `provisional` | 本组含提议数值的条目为 true：催化前体四档、星核燃料、星际微粒、原初合金锭 |
| `fields.class` | 均为 `component` |
| `fields.material` / `form` / `micro` | 合金所属材料、形态与含量（微份，1 份 = 120 微份，取自工业核心篇材料表：粉锭板 120、碎粉 30、杆线 60、管 240、齿轮 360） |
| `fields.process_tier` | 锭的加工档：星熔 7、催化 6、原初 7 |
| `fields.hot` / `cooling_only` | 星熔合金锭为热锭，只能送入冷却位，不进普通仓库 |
| `fields.produced_by` | 产出设备：星熔合金锭由熔炼舱产出，催化合金锭由催化熔炉出料口产出，微粒由微粒收集器产出 |
| `fields.burn_per_min_formula` / `burn_per_min_by_level` | 恒星核心每分钟耗星核燃料 10 × k²，燃烧档 1 到 5 依次 10、40、90、160、250 份 |
| `fields.particles_per_1000ml` | 调配催化前体每 1,000 毫升耗微粒：t7 为 1，t4 到 t6 为 0（提议 C） |
| `fields.recipes` | `inputs`、`outputs` 为 `[物品, 数量]`，`ms` 为耗时毫秒，`machine` 为机器；`null` 表示登记册未给 |
| `fields.collector_ms` | 微粒收集器每份 300,000 毫秒，出自终局 05 设计与 `archive::PARTICLE_MS` |

## 待设计

- 催化前体的调配配方（原料、数量、耗时）、再生补料每次还原的耗量：说明列只写“基础原料”“少量”，不编造。
- 星核燃料合成（星核燃料原料 100 份加微粒 1 份得 50 份）出自占位项提议 C，耗时未给，`ms` 为 `null`；合成机 `base:star_fuel_synthesizer` 的耗时与功率待设计。
- 微粒的另两项用途（t7 催化前体每 1,000 毫升耗 1 份、原初部件每件另耗 4 份）按提议 C 记录；t7 前体对不足 1,000 毫升零头的处理未给，代码向下取整。
- 原初合金锭：集齐每族致密核各 1 颗加一份超高温材料，产出数量、耗时、机器未给；“超高温材料就是星熔合金锭”仍待确认，故 `provisional: true`。
- 热锭的冷却位、冷却耗时与冷却后的形态：未给，只实现“热锭不进普通仓库”。
- 熔炼舱每批产出的星熔合金锭数、各合金形态之间的加工耗时：未给，沿用工业核心篇通用形态模板，不在本组重复。
- 耐星陶瓷粉到锭的烧结配方（数量与耗时）、耐极高温的具体数值：未给。

## 接线时需要的东西

- 物品登记：33 个 id 需要登记到物品表（`mw-items` 数据、物品分类与贴图），本任务不改。
- 配方接线：星核燃料合成走 `base:star_fuel_synthesizer`，用 `endgame_cls_component_1::synthesize`；调配催化前体的微粒耗量用 `precursor_particles`。
- 热锭：熔炼舱热锭出口接 `route(Alloy::Stellar, Form::Ingot, dest)` 检查，去普通仓库时拒绝。
- 燃料耗量面板可用 `fuel_per_minute`、`runtime_ms`；实际扣料仍走 `star_core::Core::burn`。
