# industry-materials-8 分片

组号 `industry-materials-8`，65 个 id，机制在 `crates/mw-machine/src/industry_materials_8.rs`，测试在 `crates/mw-machine/tests/industry_materials_8.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:molten_*`（fluid） | `portion_ml`：1 份毫升数，恒为 120；有对应材料的另有 `material` 与 `tier_follows_material`（档位随材料加工档） |
| `material:*`（material） | `tier` 为加工档；`fields.hardness` 硬度；`fields.conductive` 是否导电；`fields.alloy` 是否合金 |
| `base:casing_tN` | `tier` 与 `device_level`、`supply_cap` 相同：设备能级即供电等级上限 |
| `base:control_board_t1` | `extra_per_tier_above_device`=1，`max_extra`=2：每高出设备能级一级加 1 个工位，最多加 2 个 |
| `base:drive_tN` | `min_tiers_above_device`=1：比设备高至少一级时解锁超频档 |
| `base:actuator_tN` | `forming_tier`：压板、成型等执行类工艺的能级 |
| `base:fluid_part_tN` | `grants`=`fluid_port_throughput` |
| `base:hammer`、`base:file` | `fields.recipes`：`machine` 为工具 id，`inputs`/`outputs` 为 `[通用形态名, 数量]`（锭、板、杆形态尚无独立 id，用通用名） |

## 待设计（说明列未给出，不编造）

- 手锤、锉刀损耗返还的碎粉数量；锉刀手工齿轮的配比；手工配方耗时。
- 流体件各级每秒吞吐。
- 控制板的基础工位数（说明只给出“每高出一级加 1 个，最多加 2 个”），及 t2–t7 控制板（计划清单只含 t1）。
- 熔融流体的熔点、炉温与铸造配方；熔融流体各自档位只对 10 种材料给出“随材料加工档”。
- 超频档的倍率。
- 无条目标 `provisional`：说明列没有“暂定/提议”字样。
