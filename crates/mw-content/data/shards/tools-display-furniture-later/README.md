# tools-display-furniture-later 分片

展示与家具共 17 个 id（10 条登记册条目，地毯展开为 8 色）。规则见 `mw_items::tools_display_furniture_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | `display`（展示类）或 `furniture`（家具类） |
| `fields.slots` | 展示架、工具架 4 格；护甲架为 head/chest/legs/feet/main_hand 五个位置 |
| `fields.logistics_extract` | 能否被物流抽取：展示架 true，工具架与展示框 false |
| `fields.accepts` | 工具架只收 `tool`、`weapon` |
| `fields.bind_device` | 告示板绑定：`min_tier` 为 I2，`count` 1 台，显示状态摘要 |
| `fields.collision`、`colors` | 地毯 8 色，不影响碰撞 |
| `fields.seat`、`changes_spawn` | 椅子可坐，不改变重生点 |
| `fields.border_styles`、`mounts`、`embeds` | 画框 5 种边框，墙面与立面，嵌固定图案或地图 |
| `fields.auto_update`、`wall_mosaic` | 地图框随探索更新，整面墙拼成总览 |

`provisional: true`：`base:display_frame` 的 `rotation_steps`（4），登记册只写“可旋转”。

## 规则入口

`DisplayRack`、`ToolRack`（`click` 返回 `RackClick`）、`NoticeBoard`（`bind` 要求设备档位 ≥ I2，`render` 排版）、`Color8`、`sit`、`ItemFrame`、`ArmorStand`（`swap_all`）、`PictureFrame`、`MapFrame`（`hang`、`sync`）、`mosaic_region`。

## 待设计

- 没有配方：登记册没给任何一条的材料、耗时或机器，`fields.recipes` 不存在。
- 告示板的行数、每行字数上限、绑定后摘要包含哪些字段：未给，规则不设上限，摘要由接线侧传入。
- 桌子台面可放的小物件数量与摆位：未给，`TABLE_ITEM_LIMIT` 为 `None`。
- 展示框旋转步数：暂定 4。
- 画框固定图案的清单、5 种边框的名称与材质：未给，边框用编号 0 至 4。
- 地图框单张地图覆盖范围、拼图时的缩放：由调用方传入 `cells_per_map`；与地图册的联动未设计。
- 工具架对堆叠物品只挂 1 件；对“武器”的判定沿用物品类别 `tool`，登记册里是否另设武器类别待定。
- 护甲架互换时对物品标签（装备槽匹配）不做校验，接线侧负责。
