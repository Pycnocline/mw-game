# tools-animated-doors-later 分片

动画门、压力板、定时器与信号器件，共 22 个 id（18 条登记）。规则见 `mw_items::tools_animated_doors_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位，取自登记册 t0 至 t3；数据条目无档位 |
| `fields.role` | 登记册说明列的摘要 |
| `fields.only` / `default_filter` | 压力板触发对象：钢板只认玩家，木板默认全部 |
| `fields.needs` | 钢制门类需信号或钥匙 |
| `fields.blocked_when_occupied` | 推拉门内有实体则不关 |
| `fields.animation` | 卷帘动画只在客户端 |
| `fields.width`、`height`、`single_structure` | 大门宽 2 至 8、高 2 至 6，整体一个结构 |
| `fields.dye_colors`、`toggle`、`affects_physics` | 布帘 8 色、右键开合、不影响物理 |
| `fields.seconds`、`outputs` | 定时器 1 至 600 秒，脉冲或持续 |
| `fields.options` | 压力板触发对象四选项 |
| `fields.team_filter`、`same_claim`、`passable_on_signal`、`blocks_sight`、`lockable`、`signal`、`interlock`、`pair` | 对应说明列的开关性质 |

规则入口：`PressurePlate`、`PlateFilter`、`Door`、`SlidingDoor`、`Curtain`、`Clock`、`Gate::detect`、`PlayerSensor`、`WirelessPair`、`BarsDoor`、`Airlock`。

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。

## 待设计

- 配方：登记册没有任何配方，数据里没有 `recipes`。
- 按钮脉冲时长、压力板踩下与回弹延迟：未给。
- 玩家感应器半径：只写“半径内”，没有数值，规则里半径由接线侧传入。
- 定时器“持续信号”的具体波形：规则暂定为每周期末翻转一次，需设计确认。
- 活板门、栅栏门（木/钢）、摆门的开合细节（朝向、半高碰撞盒）：只写了规则同普通门或半高双开，碰撞盒留给方块登记。
- 隐现框、无线拉杆的能耗与有效距离、气密门的联锁延迟：未给。
- 卷帘门的宽度上限：只写“宽门”，未给数值。
