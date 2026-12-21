# tools-quest-guidance-later 分片

任务引导后期内容：六种任务目标类型、可选任务、前置关系、两种奖励类型、队伍共享、提交台与观察台、一键领取与进度恢复，共 15 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `economy` |
| `fields.key` / `fields.target` / `fields.judged_by` | 任务类型键名（击败、挖掘、液体提交、驯服、交互、自报）、目标对象种类、判定来源（游戏事件、提交台或玩家点击） |
| `fields.blocks_followers` / `fields.extra_reward_only` | 可选任务不拦后续任务，只给额外奖励 |
| `fields.modes` / `fields.readable_by_guide` | 前置关系的两种模式（任一满足、全部满足），指南页可读取 |
| `fields.pick` / `fields.unlocks` / `fields.count` | 任选一奖励选 1 项；配方解锁奖励解锁 1 条配方 |
| `fields.default` / `fields.option` | 队伍共享：默认全队只发放一次，选项里可改为每人一份 |
| `fields.accepts` / `fields.auto_check` / `fields.swallows_unrequested` | 提交台统一接收物品与液体，到数后自动勾选，不吞没要求的东西 |
| `fields.trigger` / `fields.takes_items` | 观察台在目标机器首次工作后算观察完成，不取走物品 |
| `fields.choice_prompt_first` | 一键领取遇到含任选一奖励的任务先弹选择 |
| `fields.source` / `fields.mark_claimed` | 进度恢复取自队友的存档，奖励记为已领取 |

规则见 `mw_economy::tools_quest_guidance_later`：独立的任务账本 `TaskBoard`（不改既有 `Book` 的存档编码）、六种目标与事件、前置判定与成环检查、提交台 `submit` 与 `ObserveStation`、领取、一键领取与恢复。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。数据条目与方块的 `tier` 填 0。

## 待设计

- 每种任务类型的具体数量、液体的计量单位（毫升或桶）：说明列只写“若干”，不编造；规则按调用方给的数量累计。
- 驯服与“使用一次”各算 1 次；对象是物品还是生物由目标键决定，两者的事件细分未给出。
- 前置里的可选任务：规则按“可选任务不拦后续任务”处理为视作已满足，“任一满足”里含可选任务时因此自动满足；是否需要更严格的写法待确认。
- 队伍共享：“每人一份”只记录领取，成员名单与离队后的归属由调用方管理。
- 一键领取遇到任选一奖励的任务不领，只列出待选；弹窗的表现形式属界面。
- 进度恢复只恢复已完成项与完成者，未完成任务的进度不恢复；多名队友存档冲突时取列表里靠前的。恢复的奖励只对恢复者记为已领取，每人一份的任务其他成员不受影响。
- 提交台与观察台的方块形状、放置规则、与机器的距离或邻接要求：未给出。
- 物品提交沿用既有 `Goal::Deliver`；`submit` 只给统一的收取规则，不收缴账本之外的物品。
- 配方解锁奖励接到哪个解锁系统：规则只返回配方标识。

## 接线时需要的东西

- 方块登记（提交台、观察台）、贴图与模型、界面（一键领取、选择弹窗、指南页的前置图）。
- `TaskBoard` 没有存档编码，接线时需另行保存；与既有 `Book` 并存。
