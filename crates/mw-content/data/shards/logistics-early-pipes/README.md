# logistics-early-pipes 分片

密封物品管 t0 至 t7、封堵件、分叉管、分拣管、抽取管、手摇柄、发条盒、小型动力机、物流扳手、发条弹簧、抽取头、分流阀芯、管道支架，共 20 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier`、`fields.same_throughput_as`、`seals_cargo_on_break`、`keeps_progress` | 密封物品管：同档物品管吞吐，拆下时货随件封存并保存进度 |
| `fields.cuts_face` | 封堵件：装在管道某一面，断开该面连接 |
| `fields.exit_order`、`skips_full_exits` | 分叉管：按出口面编号轮流分配，跳过已满出口 |
| `fields.list_per_exit_face`、`list_max` | 分拣管：每个出口面一份白名单，最多 6 项 |
| `fields.attach_to`、`per_pulse_packet_max` | 抽取管：接在容器上，每次动力脉冲抽一包最多 4 件 |
| `fields.drive`、`trigger`、`pulses_per_click` | 手摇柄：玩家右键一次让抽取管抽一包 |
| `fields.max_turns`、`release_ms_per_turn`、`pulses_per_turn` | 发条盒：上满 20 圈，每秒释放一圈抽一包 |
| `fields.pulse_interval_ms`、`energy_per_pulse` | 小型动力机：接入能源，每秒抽一包，耗 2 单位 |
| `fields.does`、`break_loaded_pipe` | 物流扳手：设置面件方向、旋转、拆装管件，拆下载货管件时按规则散落或封存 |
| `fields.used_in`、`role` | 发条弹簧、抽取头、分流阀芯：各自所属机器的主件 |
| `fields.transports`、`fixes_pipes` | 管道支架：固定管线的纯装饰件，不传输 |

规则见 `mw_logistics::logistics_early_pipes`，在已有的 `Pipes`、`Junction`、`Pump` 之上加内容规则：手摇柄、发条盒、小型动力机直接用 `Pump` 的三种驱动，数值（20 圈、每秒一次、2 单位）来自 `pump.rs` 已有常量并与说明列一致。

## 待设计

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 密封物品管各档的吞吐：说明列写“同上吞吐”，规则沿用已有物品管的档位速度（t0 至 t1 每段 1,000 毫秒，t2 至 t3 500 毫秒，t4 起 250 毫秒），待确认。
- 物流扳手“旋转”的含义：说明列没有给出，规则只按面编号 0 到 5 依次循环。
- 拆下载货管件“按规则散落或封存”的规则：规则取“普通管散落、密封管封存”，没有给出是否有其他条件。
- 物流扳手拆装管件之外的面件设置（例如面件方向的取值集合）：没有给出。
- 抽取头与分流阀芯在抽取管、分叉管、分拣管中的具体作用与数值：没有给出。
- 发条弹簧的储能与 20 圈上限的关系：没有给出。
- 抽取管接多个容器时的取货顺序：没有给出。
- 管道支架的形状与受力：没有给出。
