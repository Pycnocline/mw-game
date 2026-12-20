# tools-inventory-sorting 分片

背包整理类界面规则的 6 个数据条目。规则见 `mw_items::tools_inventory_sorting`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`wear` |
| `fields.grade` | 登记册档位：`G2`、`G3` |
| `fields.middle_click`、`left_drag`、`right_drag`、`shift_double_click` | 排序与拖动放置：中键排序，左键均分，右键逐个，Shift 双击转移同种全部 |
| `fields.buttons` | 工作台助手的两个按钮（平均分配、清空）；快速存放为 1 个按钮 |
| `fields.rotate` | 工作台助手不做旋转，值为 false |
| `fields.right_click_opens` | 背包界面右键可直接打开的面板：背包、地图、指南 |
| `fields.radius` | 快速存放的搜索范围，16 格 |
| `fields.only_existing_kinds`、`skips_locked` | 快速存放只放入容器内已有的同类，不动已锁槽位 |
| `fields.skipped_by`、`saved` | 槽位锁定：排序、快速存放、一键转移都跳过；随存档保存 |
| `fields.match`、`highlight`、`containers` | 背包搜索：按名称或标签匹配并高亮，也适用于容器界面 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。无配方。

## 待设计

- “附近 16 格”：规则里按以玩家为中心、欧氏距离不超过 16 格理解，登记册没写距离的算法，请确认。
- 标签：登记册只写“名称或标签”，没有标签表；搜索接口由调用方提供标签函数。
- 指南的物品标识：登记册没有给出，右键打开表由调用方传入。
- 锁定表的存档字段名与位置：本分片只提供读写函数，接线留给存档侧（玩家状态已有 `locked` 列表）。
