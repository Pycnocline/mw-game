# endgame-cls-reward 分片

五座终局结构的蓝图、终局勋章与五枚结构勋章，共 11 项，全部是物品（class `reward`）。规则见 `mw_endgame::endgame_cls_reward`：蓝图列缺料、勋章只发一次。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `provisional` | 蓝图与终局勋章为 false；五枚结构勋章说明列写“提议”，为 true |
| `fields.source` | 蓝图的来源：`research`（研究后得到） |
| `fields.projects_structure` | 蓝图对应的结构标识（结构本身的标识由后续接线登记） |
| `fields.lists_missing` | 搭建时同时列出缺料清单 |
| `fields.material_list` / `research_id` | 整座结构的用料表、所需研究项，均为 `pending`（说明列没给） |
| `fields.trigger` | 勋章触发条件（英文键） |
| `fields.stat_bonus` | 勋章不提供属性，恒为 false |
| `fields.commemorative` | 提议勋章是纯纪念物 |

无 `fields.recipes`：说明列没有给出任何配方。

## 待设计

- 每座结构整体的用料清单（方块与数量）：说明列只写“照图纸搭建并列缺料清单”。`Blueprint::needs` 由接线时从结构成形数据生成。
- 蓝图的研究项标识与研究成本：未给。
- “终局勋章”的“进度句号”只是定位，不影响规则；它在原初合金订单完成时发放，订单本身由后续接线调用 `Medals::observe_primal_order`。
- 储能塔勋章“存满一层”：按“当前层数的容量存满”判定，任意层数都算；若只想算单层塔，需维护者确认。
- 催化熔炉勋章“并再生全部残液”：按“至少完成一批、无在制批次、残液罐为 0”判定。

## 接线时需要

- 物品、方块登记与贴图（不在本任务）。
- 把 `Medals` 存进玩家或世界存档（`awarded`/`load`）；每个结构的 tick 后调用对应 `observe_*`，解析炉在 `Resolver::advance` 返回批次时调用。
- 蓝图的用料表与研究解锁。
