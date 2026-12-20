# world-survey-map 分片

勘测图内容 10 项：通用露头、勘测卷、勘测台、勘测图、队伍图层信标、勘测镐、勘测套 4 件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.appearance`、`shown_below_level` | 露头外观：知识等级低于 1（含无记录）时显示通用露头，达到 1 起显示主矿 |
| `fields.merge_level`、`merge_reading`、`stamp` | 勘测卷合并规则：等级取较高；读数取较晚，同刻取剩余较少；卷上记录拷贝时刻 |
| `fields.actions` | 勘测台动作：写卷、读卷、显示合并摘要 |
| `fields.single_player_overlay`、`min_marker_level` | 勘测图在单人游戏直接叠在地图上，标记从等级 1 起列出 |
| `fields.merge_scope`、`multiplayer_only` | 信标只在多人游戏生效，同队图层自动合并 |
| `fields.records_level`、`targets`、`needs_other_tool` | 勘测镐挖矿体时记录等级 1；只对矿床生效；不依赖其他工具 |
| `fields.decor`、`form` | 装饰方块，形态为标记旗、旗、牌、桩 |

规则见 `mw_survey::world_survey_map`。合并规则与验收数值取自设计文档 `docs/design/world/survey-map.md`（提案状态）。

## 待设计

- 勘测卷、勘测台、勘测镐、勘测图、信标的合成配方（输入、耗时、机器）：没有给出，未编造，本分片不含 `fields.recipes`。
- 勘测卷是否允许不同队伍交易：设计文档“待维护者确认”第 2 项。
- 队伍系统本身（成员关系）：在多人设计里确认，`team_merge` 只合并调用方传入的成员图层。
- 勘测套 4 件的外观、碰撞与是否可发光：没有给出。
