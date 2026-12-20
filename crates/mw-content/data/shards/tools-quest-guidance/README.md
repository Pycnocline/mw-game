# tools-quest-guidance 分片

任务书、主线章节 G0 至 G4 与 I1 至 I5、六个专题章节、五种任务目标类型与任务追踪，共 7 条 23 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `economy` |
| `fields.from_ms` / `fields.goal_style` / `fields.confiscates_items` / `fields.reward_replaces_required_first` | 任务书从游戏时间 0 起可用，目标为观察型，不收缴物品，奖励不替代必需首件 |
| `fields.key` / `fields.stage` / `fields.order` | 章节键名（与 `Quest::chapter` 一致）、阶段（`sandbox`、`industry`、`topic`）、同阶段内的顺序 |
| `fields.mainline` / `fields.star_marks_key_tasks` | 主线章节，关键任务带星标 |
| `fields.optional` / `fields.blocks_mainline` | 专题章节可选，不阻挡主线 |
| `fields.theme` / `fields.reward` | 建造、战斗、导航三个专题的主题与完成奖励（装饰奖励袋或便利物品） |
| `fields.judged_by` / `fields.event` / `fields.consumes_items` | 任务类型由游戏事件判定，不收缴物品；对应事件名 |
| `fields.gate` / `fields.max_tracked` / `fields.direction_hint` / `fields.one_key_close` | 任务追踪：G0 阶段、最多 3 个、目标处方向提示、可一键关闭 |

规则见 `mw_economy::tools_quest_guidance`，与既有 `Book`、`Quest`、`check_rewards`、`check_chapters` 配合。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。`tier` 对数据条目填 0，它们没有档位。

## 待设计

- 具体任务清单（每章有哪些任务、星标是哪几个、奖励具体物品）：Issue 没有给出，不编造；规则只管类型、章节归属、进度与追踪。
- 五种任务类型与既有 `Goal` 的对应：当前按“获得算观察、成形算制作、放置、抵达、交付一一对应”处理，是实现假设；是否要给“制作”单独的事件待确认。
- 专题章节的解锁阶段与完成奖励的具体内容：只给了“装饰奖励袋或便利物品”。
- 方向提示的表现形式（箭头、距离、跨区域时的处理）：规则只给水平面上的各轴符号。
- 追踪列表的存档：本分片不改存档编码，调用方自行保存。
- 主线任务数范围沿用既有 `check_chapters`（10 至 25），不在本分片登记。
