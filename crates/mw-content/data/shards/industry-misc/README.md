# industry-misc 分片

组号 `industry-misc`，49 个 id，机制在 `crates/mw-machine/src/industry_misc/`（按职责分七个文件），测试在 `crates/mw-machine/tests/industry_misc.rs`。数值只取自登记册说明列，无条目标 `provisional`（说明列没有“暂定/提议”字样）。`null` 表示说明列没有给出该数值。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:order_terminal_t1` | `shows`：首批交期、整单交期、峰值功率、能耗、卡点原因 |
| `material:stone` | 加工档 0，硬度 4，不导电，矿物，`forms` 粉与碎粉，`crush_byproduct` 石粉 |
| `base:assembly_line_controller_t3`..`_t7` | 分段流水，缺料只卡一段 |
| `base:line_segment` | 自带本段输入口，`capacity_batches` 1 |
| `base:culture_controller_t2`..`_t4` | `manages`：接种、翻倍、断供减半、批产量；`seed_item`、`feed` |
| `base:source_chamber` | 放入多根源棒，按各自半衰期整段减半，累计强度 |
| `base:nutrient`、`base:culture_sample` | 培养罐饲料；接种用，取自特产稀有材料，首件 |
| `base:source_rod_t1`..`_t3` | 初始强度与半衰期各档不同，均为 `null`（待设计） |
| `base:beam_controller_t4`..`_t7` | 束能窗口与加速器，窗口内才推进 |
| `base:accelerator_t1` | 束能净增每秒 50，耗能每秒 30 |
| `base:accelerator_t2`、`_t3` | 数值 `null`，只记 `at_least_net` 50、`at_least_power` 30（“50 起、30 起”，高档增速更快） |
| `base:regulator` | 不高于下阈值开、不低于上阈值关，阈值窗口内设定 |
| `base:forming_controller_t2`..`_t6` | `modes`：压板、车削、拉丝、成型 |
| `base:ore_complex_controller_t2`..`_t6` | `modes`：破碎、洗选、尾砂分离 |
| `base:server_room_controller_t2`..`_t5` | 产出算力，冷却不足只停产不损坏 |
| `base:compute_rack` | `compute_per_s` 100，`room_level` 1 |
| `base:research_bench_t3` | 放样品扫描，耗算力，完成按存档永久解锁配方 |
| `base:compartment_tank_controller_t1`..`_t4` | 每格一种流体，预留时绑定格子 |
| `base:tank_cell_t1`..`_t4` | `capacity_ml`：t1 为 100000，其余 `null` |

## 实现取舍

- 装配线的一步是一次交接计数，不是时长；从末段往前依次交货、前移、首段开工，所以缺料只让上游堆住，下游照常流出。
- 培养罐：接种取 1 份菌种得 1 单位；每个周期营养够则翻倍，不够则减半（向下取整，1 单位减半即灭）。营养每周期用量由调用方传入。
- 源棒按整段减半：龄期每满一个半衰期强度右移一位，期间不变。
- 束能腔每毫秒推进一次，保证拆分时间不影响结果；窗口理解为配方要求的束能区间，与调节器阈值分开。
- 机房：算力机柜每座每秒 100（一级），按柜数相加；说明列写“一座一级机房每秒 100”，柜数与机房的关系取每柜计。不足 1 的零头结转，拆分时间总量不变。
- 分格储罐：预留先找已绑定同流体且有余量的格，再找空格；预留量与已存量分开记。

## 待设计（说明列未给出，不编造）

- 订单终端：卡点原因的完整列表；预览按单机逐批顺序估算。
- 装配线各档（t3–t7）的段数、各段用料；培养罐菌群上限、批产量、营养用量。
- 源棒三档的初始强度与半衰期；放射源仓容量与辐射对环境的效果。
- 加速器二、三档增速与耗能；束能腔窗口范围、束能损耗；束能腔各档差异。
- 成型族、选矿族的各工艺配方与各档差异。
- 机房各档算力倍率、冷却需求；研究台的样品、算力开销与可解锁配方。
- 分格储罐二至四档单格容量与格数。
- 石的“粉与碎粉”两种形态的区别与石粉的比例。
