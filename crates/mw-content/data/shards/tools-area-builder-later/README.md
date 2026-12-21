# tools-area-builder-later 分片

区域建造器一至三型、卷尺、空白/增速/节能升级件、取料接口件、移动模式、铺线模式、测绘桩，共 11 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.region_edge_limit`、`blocks_per_second`、`energy_per_block`、`line_tier` | 建造器：区域每条边上限 16 / 32 / 64，每秒 20 / 80 / 320 块，每块 10 能量，随 t3 / t4 / t5 产线出现（档位为提议，故 `provisional`） |
| `fields.ops` | 五种操作：填充、清除、替换、复制、粘贴 |
| `fields.points`、`shows`、`dotted_line_ms`、`places_blocks`、`consumed` | 卷尺：两点出三向距离与体积，虚线留 60 秒，不放置不消耗 |
| `fields.max_per_builder` | 升级件：每台最多装 2 件 |
| `fields.rate_multiplier`、`energy_per_block_multiplier` | 增速：速率 ×2，单块耗能不变 |
| `fields.energy_per_block_divisor`、`conflicts_with_rate` | 节能：单块耗能减半，与增速不冲突 |
| `fields.pulls_from_network`、`returns_to_network`、`without_link` | 取料接口件：联网存储取料与退料；不装只用背包 |
| `fields.clears_source` 等 | 移动模式：原处清除、新处放置，两侧都计撤销与能量 |
| `fields.lays`、`auto_corner_shape`、`stops_when_short` | 铺线模式：线缆、管道、导轨，转角自动取形，缺料停在当前位置 |
| `fields.marks_corner`、`dotted_frame_between_two`、`selection_for` | 测绘桩：标角，两桩之间虚线框，可作选区 |

规则见 `mw_gear::tools_area_builder_later`：`Builder`（`install`、`rate`、`energy_per_block`、`usable`）、`Region`、`advance`、`Limits`、`Outcome`、`Stop`；`undo::UndoLog`；`modes::{measure, dotted_line_visible, stake_selection, plan_move, plan_route, copy_config, paste_config}`。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`；空白升级件“与目标升级同合成”的具体配方也未给出。
- 三档所需产线级别（t3 / t4 / t5）为提议，待维护者确认，也可能改为一至三型同时在 t3 解锁。
- “区域上限 16 / 32 / 64 立方”按每条边不超过该值实现（沿用设计稿 16×16×16），不是总体积。
- 升级件叠放细则为提议：增速与节能各至多一件、合计至多 2 件；取料接口件是否占这 2 个位置未给出，规则里不占。空白升级件本身不能装。
- 复制不耗能、不限时（提议）；说明只写“每放置或清除一块耗 10 能量”。
- 替换同时要材料与退料空间；铺线模式的每秒速率、路径允许的折线形式（规则只接受沿单轴的路点）与线缆、管道、导轨的具体形状编号未给出。
- 撤销保留 5 次来自设计稿，仍待维护者确认；领地、加载状态、仓储权限与返还空间的复核由接线方在 `UndoLog::undo` 之外做，规则只复核格子版本。
- 卷尺“三向距离”按坐标差与含两端的边长两种读数都给出，界面显示哪一种待定。
- 接线时需要：方块登记（三型建造器、测绘桩）、物品登记、界面（模式与缺料清单）、联网存储取退料、领地检查、`mw-play` 存档与测绘桩虚线框的绘制。
