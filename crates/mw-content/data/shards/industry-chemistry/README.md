# industry-chemistry 分片

组号 `industry-chemistry`，23 个 id，机制在 `crates/mw-machine/src/industry_chemistry.rs`，测试在 `crates/mw-machine/tests/industry_chemistry.rs`。数值只取自登记册说明列，无条目标 `provisional`（说明列没有“暂定/提议”字样）。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:chem_controller_t2`..`_t6` | `modes`：`reaction`、`crack_light`、`crack_heavy`；`bed` 指向催化床；`recipes`：两档裂解（重油加氢得轻油，氢 20、40 毫升，其余数量 `null`） |
| `base:tower_controller_t2`..`_t5` | `min_layers` 1、`max_layers` 5；规则：收集前 k 种馏分，余量成 `base:residue_oil_k<k>` |
| `base:tower_layer` | `layers`：层号、流体、毫升（100、300、250、250、100） |
| `base:catalyst_bed` | `batches_per_catalyst` 50，从耗材口取 `base:catalyst` |
| `base:light_gas`..`base:bitumen` | `layer` 层号，`ml_per_run` 每次运转的收集量；轻气 `burn_allowed_explicitly`，焚烧单列损耗 |
| `base:residue_oil_k1`..`_k4` | `tier` 即 k；`keeps`：尚未分出的馏分；只能由层数更多的塔继续分离 |
| `base:hydrogen` | `ml_light` 20、`ml_heavy` 40 |
| `material:plastic` | 加工档 2，硬度 2，不导电，聚合物，用途绝缘与外壳 |
| `base:catalyst` | 耗材，每份供 50 批 |

## 实现取舍

- 一次运转按表格收集量计，不假设入料体积；k 层塔的残油保留第 k+1 至 5 层的表格量。
- 催化床在每个 50 批窗口的第一批开始时取 1 份催化剂，缺料则整批不启动；说明列只写“每 50 批扣 1 份”，扣在窗口首批还是末批没有写明，这里取首批。
- 启动批次先查氢再取催化剂，两样都够才扣，不留半扣状态。

## 待设计（说明列未给出，不编造）

- 塔的入料体积、单次运转耗时、功率，以及各档（t2–t6、t2–t5）与层数的对应。
- 塔层的下限（实现取 1 层）。
- 反应模式的配方（塑料从何而来）、裂解的重油用量与轻油产量、耗时。
- 轻气焚烧的触发条件细节（实现只在调用方明确允许时焚烧溢出部分，并单列）。
- 化工控制器各档差异；换模是否要求空闲。
