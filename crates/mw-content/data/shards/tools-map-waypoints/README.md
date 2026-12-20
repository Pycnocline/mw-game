# tools-map-waypoints 分片

路牌、地图、指南针、路标光柱、六个地图图层、小地图与寻路项链，共 12 项。规则见 `mw_items::tools_map_waypoints`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 条目类别：`block`、`item` |
| `fields.grade` | 图层、小地图的档位：`G1/I2`、`G1` |
| `fields.lines`、`arrows`、`arrow_targets`、`team_visible` | 路牌：三行文字、一个箭头，箭头指向方位或某个路标，队伍可见 |
| `fields.opens`、`cache_unit`、`cache` | 地图：手持展开地图界面，按区块缓存颜色与高度 |
| `fields.points_to` | 指南针：出生点或选定路标 |
| `fields.manual_waypoint`、`beam_toggle`、`team_visible_option` | 路标光柱：手动路标的世界显示，可关闭，可设为队伍可见 |
| `fields.layer`、`shows`、`fault_color`、`keep`、`slice`、`offline` | 图层规则：矿脉只显示已探测矿床；设备异常标红；死亡点记最近 3 次；洞穴层按高度切片只显示走过的洞道；队友层显示在线队友的位置与朝向，离线不显示 |
| `fields.corner`、`shows`、`hides`、`closable`、`zoomable` | 小地图：角落缩略图，只显示已探索地表（与路标、死亡点），不显示生物与他人，可关闭与缩放 |
| `fields.effect`、`screen_edge` | 寻路项链：效果类“指引”，屏幕边缘显示最近路标方向 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。均无配方。

## 待设计

- 领地图层 `base:layer_claim`：登记册没有给规则，只登记条目。
- 各物品的制作配方与材料：登记册未给。
- 区块边长、小地图缩放档位与显示半径、路牌每行字数上限：未给，规则里由调用方传入。
- 方位的八向划分是实现约定（按 5/12 近似 tan 22.5°），登记册只写“箭头方向”。
- “最近路标”按水平距离平方比较，距离相同取编号小者；登记册未写算法。
- 队伍可见的广播范围与权限：属联机接线，不在本规则内。
