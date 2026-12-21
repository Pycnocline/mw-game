# tools-map-waypoints-later 分片

地图与路标后期组的 8 个条目：5 个数据条目（`kind: data`）、地图册与遗物罗盘 2 个物品、地貌沙盘 1 个方块。
规则见 `mw_items::tools_map_waypoints_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`data`、`claims`、`item`、`block` |
| `tier` | 档位：地图册与遗物罗盘 2，地貌沙盘 3；数据条目为 `null` |
| `fields.views`、`cycle` | 底图四种视图（昼、夜、等高线、洞穴），按序循环切换 |
| `fields.overlay`、`purpose` | 区块边界网格叠加层，用于圈地与领地规划 |
| `fields.shown_at`、`shows` | 区域名显示位置（地图、屏幕角落）与内容（区域名、档位提示）；地貌沙盘显示地形高度 |
| `fields.sort_by`、`toggle`、`colors`、`icon_editable`、`death_point` | 路标管理：三种排序、可启停、8 色、可改图标、死亡点自动生成并可清除 |
| `fields.recipient`、`receive_as`、`format`、`code_prefix`、`checksum` | 路标分享：发给队友，对方可保存或临时作为光柱；短码以 `W1-` 开头，带 4 位十六进制校验 |
| `fields.holds`、`open_behavior`、`zoom`、`recenter`、`share_with_team` | 地图册：收纳多张地图、打开自动翻到所在位置、可手动缩放与居中、仅联机时可共享给队伍 |
| `fields.points_to`、`fallback`、`shows_distance` | 遗物罗盘：指向最近一次遗物箱，没有则指向家标记，不显示距离 |
| `fields.explored_only`、`zoomable` | 地貌沙盘只显示探索过的部分，可缩放 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。全部条目无配方（登记册没有给出配方）。

## 待设计

- 短码格式：登记册只写“一段可复制的短码”，`W1-` 前缀与校验算法是本规则的实现选择，请确认。
- 死亡点：登记册没写保留个数与默认名称；规则每次死亡新增一个，名称固定为 `death`，请确认。
- 路标可选图标的清单与编号：没有给出，图标按编号由调用方解释。
- 区块边长、地图册每页范围、最大缩放档：没有数值，由调用方传入。
- 区域与档位提示的来源：区域矩形由调用方提供。
- 遗物罗盘：“最近一次”按死亡时刻最大理解；八向方位的分界用 5/12 近似 tan22.5°，请确认。
- 地貌沙盘与地图册的配方、尺寸、联机共享的具体范围：登记册没有给出，本分片不含配方。
