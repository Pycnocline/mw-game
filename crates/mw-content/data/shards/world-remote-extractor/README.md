# world-remote-extractor 分片

组号 `world-remote-extractor`，9 个 id，机制在 `crates/mw-oredist/src/world_remote_extractor.rs`（成分轮次沿用已有 `extractor.rs`），测试在 `crates/mw-oredist/tests/world_remote_extractor.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:extractor_controller` | `tier` 6；`counts_only` 只计入勘测到完整成分的矿床类型；`interval_ms_by_tier` 能级 6 为 2000、能级 7 为 1000，每次 1 块 |
| `base:extractor_casing_t6`、`_t7` | `tier` 6/7；结构外壳 |
| `base:extractor_io` | 产出矿石的出口 |
| `base:extractor_power_port` | 接入高功率电网 |
| `base:extractor_medium_port` | 接定向介质，每 10 块 1 份 |
| `base:item_medium_focus_a`、`_b`、`_c` | `tier` 6；`blocks_per_unit` 10；`weight_bonus` 5：选定成分权重加 5 |

无条目标 `provisional`：说明列没有“暂定/提议”字样。

## 待设计（说明列未给出，不编造）

- 三种介质 a、b、c 各自对应哪一种成分（实现里选定成分由调用方传入）。
- 介质耗尽后塔是否停工（实现暂按继续出块、不再加成）。
- 介质按整批 10 块在批末结清，不足一批的尾部不加成、不扣料（实现约定）。
- 能量口所需功率、外壳的尺寸与结构校验、输出口的吞吐。
- 一次出块得到哪种矿块、块与矿石数量的换算。
