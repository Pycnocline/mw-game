# world-mobile-stations-later 分片

组号 `world-mobile-stations-later`，6 个 id，机制在 `crates/mw-oredist/src/world_mobile_stations_later.rs`（质量、推力、燃料沿用 `world_mobile_stations`），测试在 `crates/mw-oredist/tests/world_mobile_stations_later.rs`。

## 字段表

| 条目 | 种类 | 字段 |
| --- | --- | --- |
| `base:station_mass_scale` | block | `mass_per_block` 1：显示正上方方块的质量，用于动工前估算 |
| `base:station_config_terminal` | block | `sets` 名称、星图图标、颜色；名单与停靠权限面板共用；`name_max_chars` 32 为实现自拟，`provisional: true` |
| `base:trophy_world_first_station` | trigger | 首次完成一个航段触发，只一次 |
| `base:station_nav_console` | block | 读数质量、总推力、每航段燃料；选择目标轨道位置 |
| `base:station_permission_panel` | block | 三档 `everyone`、`listed`、`owner_only`；默认 `owner_only` 为实现取值 |
| `base:station_window` | block | `mass` 1，透光，外观 |

## 待设计（说明列未给出，不编造）

- 每航段耗时：说明列只说“显示每航段时间”，没有公式，航行台读数不含时间。
- 目标轨道位置的集合、距离与选择界面。
- 站名长度上限、图标与颜色的可选范围。
- 权限默认档：实现取“仅所有者”，说明列未指定。
- 称重台一次称几格（正上方一列还是单格）：实现只做每块 1 点的求和。
- 站窗的外观与透光程度。
