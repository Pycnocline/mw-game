# 勘探、地图与领地、回家点职责边界（#1050）

> 关联：Issue `#1050`（自 `#803` 第 2 项拆出）、`#1017`。
> 遵循[决策 0007](../../decisions/0007-platform-and-dlc.md)：底座（`mw-map`、`mw-play`）不依赖任何玩法包（`mw-survey`、`mw-claims`、`mw-mod-*`）。

## 一、`mw-survey` 与 `mw-map` 职责划分

此前两包同时存在个人路标/死亡点（`mw-survey::Book` 对旧的 `mw-map::Waypoints`，后者后来并入路标域 `mw-mod-waypoints` 并已删除）与地表地图数据（`mw-survey::Tile` / `TileSave` 对 `mw-map::MapCache`）。经 `#1050` 去重后，唯一归属如下：

| 能力 | 唯一归属 | 说明 |
| --- | --- | --- |
| 地表列缓存与 RGBA 渲染 | `mw-map` | `MapSource`、`MapCache`、`Viewport`、`render` |
| 个人路标与死亡点 | `mw-mod-waypoints` | `WaypointsSnapshot`（存档域 `waypoints_state`，单机与服务端同格式） |
| 聊天坐标解析 | `mw-map` | `CoordSpan`、`parse_coords`（已自 `mw-survey` 迁入） |
| 只读叠加标记投影 | `mw-map` | `MarkerKind`、`OverlayMarker`（纯数据 DTO，零玩法依赖） |
| 勘探图层与知识等级 | `mw-survey` | `Layer`、`Entry`、`Reading`、`merge_entry`（幂等/交换/结合合并） |
| 探测器分级扫描与勘测卷 | `mw-survey` | `scan`、`SurveyWorld`、`deposit_view`、`field_view`、`to_scroll`/`read_scroll` |
| 勘探已见区块集合 | `mw-survey` | `Seen`（独立为 `seen.rs`，不再依赖 `mw-world`） |
| 挖矿/状态只读查询 | `mw-survey` | `look_lines`、`find_item` |

### 依赖与存档兼容

- 移除 `mw-survey` 对 `mw-world` 的直接依赖，现仅依赖 `mw-save`。
- 移除 `mw-survey` 中的 `book.rs`、`coords.rs`、`tiles.rs`、`persist/tile.rs`（`TileSave` / `TILE_DOMAIN`）与 `tests/map.rs`。
- `SurveySave` 的二进制格式保留原位标志编号：`layers` 仍为位 `0`（`1`），`seen` 仍为位 `2`（`4`），合法旧勘探存档字节完全兼容；位 `1`（`2`，原个人路标 `Book`）与任何未知标志位在 `load_state` 时显式报错拒绝且不修改内存状态。
- 宿主需要把勘探结果或领地范围画在地图上时，将 `mw-mod-survey` / `mw-mod-claims` 只读快照单向转换为 `mw_map::OverlayMarker` 传入地图渲染层。

## 二、`mw-claims`、`mw-play::admin`、`mw-play::life` 与路标域的家回退存储职责划分

四项看似重叠的状态各司其职，严禁跨界写入：

| 概念 | 唯一权威来源 | 持久化位置 | 边界约束 |
| --- | --- | --- | --- |
| 世界出生点 | `mw-play::admin`（`Admin::spawn`） | `WorldMeta::spawn` | 任何个人重生点、个人回家点操作都不得修改它 |
| 传送执行与落点抬升 | `mw-play::admin`（`teleport` / `settle_teleport`） | 仅运行期（待加载落点） | 只执行目标坐标传送，不保管领地或回家点规则 |
| 个人重生点 | `mw-play::life`（`Life::respawn`） | `WorldMeta.records` 的 `respawn` 和 `respawn_bed` | 由床铺或 `/spawnpoint` 更新，死亡复活使用 |
| 个人回家点与领地权限 | `mw-claims` / `mw-mod-claims` | `base:claims` 存档域 | 含队伍、三档权限、10 秒引导与 10 分钟冷却；启用 `claims` 时唯一权威 |
| 回家点回退存储 | `mw-mod-waypoints`（`home` 命令） | 存档域 `waypoints_state` | 关闭 `claims` 时各维度的家都在这里；启用 `claims` 时只存非主维度的家，主维度归领地域。不再读旧 `waypoints.txt` |

个人重生点随世界元数据同代提交（#1075）。开档先读有效的 `respawn`，仅当它缺失或无效时才从旧版 `vitals.txt` 首行补取坐标。二者冲突会发出读档提示。床绑定必须与元数据中的重生点对应。未设置或清除重生点时显式写入 `none`，移除床绑定，避免旧首行使已清除的位置重新生效。

桌面端只把生命值和氧气写入 `vitals.txt`。世界提交失败时保留旧格式，成功后首次改写前将原文件备份为 `vitals.txt.bak`，重名时追加编号。备份不参与读档。

桌面端入口 `client/desktop/src/overlay/home.rs` 按 `#[cfg(feature = "claims")]` 维持单一来源：启用时走 `mw_mod_claims::sync_local_home`，关闭时走路标域的 `home`。
