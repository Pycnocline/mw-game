# world-deep-ruins-later 分片

分层遗迹后期内容 6 项：遗迹层图、遗迹暗门、遗迹罗盘、远域与深层遗迹档案、深层遗迹奖杯。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.shows`、`shows_contents`、`per_layer`、`comes_with` | 层图每层一张、由该层档案附带，显示格局与封门位置，不显示箱内物品 |
| `fields.min_layer`、`found_by`、`look`、`exclusive_reward` | 暗门只在第 2 层及以下墙面，用探岩杆点击发现，外观近遗迹砖，不藏独占奖励 |
| `fields.on`、`once`、`layer` | 奖杯：首次打开第 4 层封门并取出档案，只触发一次 |
| `fields.range`、`target`、`no_target`、`gives_layer` | 罗盘指向 256 格内最近的塔基残标，找不到不指向，不给层数 |
| `fields.layer`、`marks`、`min_dist`、`max_dist` | 远域档案：第 3 层产出，标出 1,024 至 2,048 格内 3 个矿床的位置与主矿 |
| `fields.upgrades`、`to_knowledge_level` | 深层档案：第 4 层产出，把 1 个矿床直接升到知识等级 2（完整成分） |

规则见 `mw_ruins::world_deep_ruins_later`。

## 待设计

- 层图的显示形式与封门位置的图例：没有给出。
- 暗门的出现数量与位置规则：只给出“第 2 层以下墙面”，没有给出每层个数。
- 罗盘方位的量化粒度：本实现用八向，说明列没有规定。
- 远域档案在可选矿床多于 3 个时如何挑选：本实现按距离再按坐标取最近 3 个，待确认。
- 深层档案挑选哪个矿床：没有给出，规则只升调用方指定的一个。
