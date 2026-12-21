# tools-floor-markings-later 分片

喷涂罐、8 色涂料、紫外涂料、刮刀、粉笔、30 种贴花数据条目与贴花对齐，共 43 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `base:spray_can` `fields.paint_per_use` | 喷涂罐：每画一个贴花耗 1 点涂料 |
| `base:paint_*` `fields.color`、`produced_by` | 8 色涂料，一级产线可生产 |
| `base:paint_uv` `fields.visible_only_under` | 紫外涂料（t2）：只在紫外灯下可见 |
| `base:decal_*` `fields.group` | 贴花图案：`basic` 直线/转角/箭头/斜纹，`road` 虚线/双线/警示条，`extra` 十字路口/丁字路口/尽头/边线/方框/车道/条纹，`digit` 数字 0 至 9，`symbol` 警告/电力/流体/出口/禁入/禁踏 |
| `base:scraper` `fields.refund_paint`、`damages_block` | 刮刀：清除贴花，不返还涂料，不伤方块 |
| `base:chalk` `fields.lifetime_ms`、`uses_decal_slot`、`uses_paint` | 粉笔（t0）：临时标记存留 120000 毫秒，不占贴花槽，不耗涂料 |
| `base:ui_decal_layout` `fields.auto_corner` | 贴花对齐：沿已有贴花对齐续接，连续铺线时转角自动换形状 |

## 规则入口

`mw_items::tools_floor_markings_later`：`Canvas`（`spray`、`scrape`、`chalk`、`chalk_count`、`expire_chalk`、`visible`、`lay_route`）、`Decal`、`Color`、`Mark`、`Face`、`SprayError`、`shape_for`、常量 `CHALK_LIFETIME_MS`、`PAINT_PER_SPRAY`。

## 待设计

- 所有条目的配方（涂料产线配方、喷涂罐、刮刀、粉笔、紫外涂料）：没有给出，本分片不含 `fields.recipes`。
- 喷涂罐的涂料容量、涂料如何装进罐：没有给出，规则只接收调用方传入的剩余点数。
- 每个面的贴花槽数：说明只提到“不占贴花槽”，没有数值；`Canvas::new` 由调用方传入。
- 贴花能否叠放、同一槽覆盖旧图案的规则：没有给出；当前规则是槽满即拒绝。
- 贴花在墙面的朝向与旋转的界面操作：属客户端；规则只存 0 至 3 的旋转。
- 紫外灯本体与照射范围：未在本组，规则以调用方传入的“是否被紫外灯照到”判断。
- 对齐的接线：规则只对地面线型做四邻接换形，未给出斜向、台阶与墙面的续接；贴花对齐界面的开关与提示属客户端。
- 贴花的贴图与模型、方块与物品登记、存档、`mw-play` 接线：留给主线程。
