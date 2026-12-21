# tools-misc-later-2 分片

框架覆面三种与框架槌、靶块、掉落收集器、计步器、砍刀、扳手、日照与月相传感器、改装台与精密改装套件、熟练度 2 至 5 级奖励，以及生成区域覆盖层、档位阶梯图、工艺流程图、配方一键填充、用途查询、物品标签、掉落查询、熟练度进度条八项界面数据，共 20 条 25 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.overlay` / `fields.applies_to` / `fields.changes_physics` | 覆面雪/藤/苔：只叠在框架顶面，不改变物理属性 |
| `fields.ops` | 框架槌的三类操作：切换形态、拆下贴面、复制贴面 |
| `fields.size_x` / `size_y` / `size_z` / `fields.slots` / `fields.energy` | 掉落收集器范围东西 5、竖直 3、南北 5，内置 9 格，不耗电 |
| `fields.area` / `fields.clears` / `fields.drops` / `fields.wear` | 砍刀清除身前 3×3 的草、叶、藤，只产生这些植被的普通掉落，耐久低耗（无数值） |
| `fields.rotate` / `fields.dismantle_preview` / `fields.recheck` / `fields.keeps_face_settings` | 扳手右键旋转、潜行右键预览拆卸并重查身份/版本/权限，保留六面设置 |
| `fields.invertible` / `fields.strength_min` / `fields.strength_max` | 日照传感器可翻转；月相传感器强度 1 至 8 |
| `fields.consumes` / `fields.duration_ms` / `fields.adds_slots` / `fields.per_tool_limit` / `fields.needs_power` | 改装台消耗 1 个精密改装套件，60000 毫秒加 1 个槽，每把工具一次，需供电 |
| `fields.produced_by` | 精密改装套件：三级产线订单生产 |
| `fields.level` / `fields.reward` / `fields.slots` / `fields.efficiency_pct` / `fields.hardness_tier` / `fields.once` | 熟练度 2 级槽 +1、3 级效率 +10%、4 级槽 +1、5 级淬炼（硬度等级 +1，仅一次） |
| `fields.gate` / `fields.shows` / `fields.level_up_notice` / `fields.popup` | 界面数据的解锁阶段（I1、G2）、显示项、升级时屏幕边缘提示一次且不弹窗 |
| `fields.read_only` / `fields.sources` | 掉落查询只读，按生物、宝库、奖励袋查看 |

规则见 `mw_items::tools_misc_later_2` 的 `frame_tool`、`gadgets`、`wrench`、`sensors`、`modbench`、`mastery`、`overlay`、`lookup` 子模块。`tier` 对数据条目填 `null`（阶段写在 `fields.gate`）。说明列没有“暂定”或“提议”的数值，因此没有条目标 `provisional`；本组没有任何配方，不写 `fields.recipes`。

## 待设计

- 精密改装套件的配方与产线订单的用料、数量、耗时，改装台的耗电量：Issue 没有给出任何用量，不编造。
- 框架槌切换形态的顺序（当前按斜坡、内角、外角、半砖、楼梯、分层方块循环）、复制贴面后怎样使用、覆面能否被槌拆下：未给。
- 覆面的叠放规则细节（是否随季节或天气自动生成、能否叠多层）：未给，规则只限制“顶面”。
- 靶块输出信号的脉冲长度与强度、命中次数的清零方式：未给；规则里命中后输出信号，由接线层决定何时收回。
- 计步器“一步”的判定（按移动距离还是按动作）与速度单位：未给；规则只提供累计与“毫米每秒”换算。
- 掉落收集器范围的中心与朝向（当前取以收集器为中心）、吸入的速度、能否过滤：未给。
- 砍刀的具体耐久损耗点数（当前一击记一次）、能否清除其他植被、被清除植被的掉落表：未给。
- 扳手可旋转的方块范围、六面设置的内容：未给；拆卸只做身份、版本、权限的复核与设置保留。
- 白天与夜晚的时间分界：未给，由调用方传入“是否白天”；月相的排列顺序与强度的对应（当前序号 0 至 7 对应 1 至 8 档）：未给。
- 生成区域覆盖层的亮度阈值与颜色：未给，阈值由调用方给出（游荡者的生成亮度上限为 3，见 tools-misc）。
- 档位阶梯图每档要列出的具体产线、电力与存储名单、工艺流程图的布局：未给。
- 配方一键填充的“解锁状态”来源、用途查询的“已解锁”判据、物品标签的词表与各物品燃烧时长、掉落表内容与概率的取整方式（当前千分比向下取整）：未给。
- 熟练度的经验曲线与最高等级（说明列只给到 5 级）：未给，经验阈值由调用方给出；淬炼的具体硬度等级换算由工具规则决定。
