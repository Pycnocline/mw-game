# world-orbital-mining-later 分片

组号 `world-orbital-mining-later`，16 个 id，机制在 `crates/mw-oredist/src/world_orbital_mining_later.rs`（抽吸表与单趟时序沿用 `orbital`），测试在 `crates/mw-oredist/tests/world_orbital_mining_later.rs`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:station_siphon_t1`、`_t2` | `tier` 6、7；只装在气态轨道位；同深度产率相同，耗能不同 |
| `base:station_siphon_pipe` | `per_depth` 4；实现按“深度 d 需 4×d 段”，说明列“每个深度需要 4 段”可读作每级 4 段或总 4 段，故 `provisional: true` |
| `base:station_siphon_casing` | 决定可接流体口数量（数量未给出） |
| `base:siphon_depth_panel` | 深度 1 至 4，列出流体与每周期产量（400、800、1600、3200，来自 `orbital::siphon`） |
| `base:lift_motor_t1`..`t3` | `module_slots` 4、8、12；槽位灰显并提示所需电机等级 |
| `base:lift_cable`、`lift_casing_*` | 塔体成形必需件，缺则不成形 |
| `base:lift_filter_panel` | 白名单或黑名单；被排除类型不进序列，序列位置清零 |
| `base:lift_booster_port` | 加成数值待评审，`provisional: true`；不改变轮询次序 |
| `base:lift_drone_dock` | 显示在途、在仓、待补数量 |
| `base:trophy_world_first_lift` | `trigger`，首趟往返带回矿块时触发一次 |

## 待设计（说明列未给出，不编造）

- 一、二级抽吸器的耗能数值；抽吸外壳对应的流体口数量。
- 管段数的确切读法（见上）；抽吸周期的时长。
- 各级电机的模块等级上限：说明列只说“与模块等级上限”，没有数值。
- 升降塔缆的所需段数与塔体尺寸。
- 增益口的介质种类与加成数值。
- 无人机每趟所需架数与补充配方。
