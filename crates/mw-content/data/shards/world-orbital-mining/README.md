# world-orbital-mining 分片

组号 `world-orbital-mining`，17 个 id，机制在 `crates/mw-oredist/src/world_orbital_mining.rs`（单趟时序与调度沿用已有 `orbital.rs`），测试在 `crates/mw-oredist/tests/world_orbital_mining.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:lift_core`、`lift_shaft`、`lift_module_slot` | `tier` 7；模块槽 `modules_per_slot` 1 |
| `base:lift_collector` | `stations` 1；`distance_min` 1、`distance_max` 100；往返 2d+20 秒；`blocks_per_trip` 64 |
| `base:lift_distance_panel` | 设定距离，列出候选矿团类型、每轮比例（千分数）与成分 |
| `base:lift_output_port`、`lift_power_port` | 矿块送回地面的出口；接入电网 |
| `base:item_ore_chunk_clump_a`..`d` | `tier` 3；`clump_type` 对应类型下标 0..3 |
| `base:mat_clump_a`..`d` | `tier` 3；对应类型的主产物 |
| `base:item_drill_bit` | `tier` 7；每 8 趟 1 个，按趟累计余量 |
| `base:vehicle_drone` | 采集模块派出，按趟计耗，可不实体化 |

无条目标 `provisional`：说明列没有“暂定/提议”字样。

## 待设计（说明列未给出，不编造）

- 四类矿团的名称、适用距离范围、权重与成分（由矿团类型表给出，不在本分片）。
- 矿团材料与矿块的换算与加工配方。
- 升降塔主体的尺寸、塔身段数与高度、每座塔可装的模块槽数量。
- 能量口所需功率与采集模块耗电。
- 无人机是否实体化及其外观；钻头耗尽时是否停工。
