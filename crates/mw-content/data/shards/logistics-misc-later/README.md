# logistics-misc-later 分片

零散物流条目 30 条，展开 36 个 id：工作台面件、联箱工作台、样本过滤卡、大过滤卡、弃物槽、弃液槽、加压流体条、线槽库存面板、吸物箱、定向管、过滤抽取管、终端管、吸风扇、同频桶、调度信号口（入、出）、挂线中继、接头集束、信号口件、长途端口与长途管（物品、流体）、长途核心、遥窗、遥取器、展示箱、防爆柜、防爆板、防爆罐、缓冲箱 t0 至 t3、取回节点、液体抽送节点。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.crafts_from`、`output_to`、`takes_from`、`manual_only` | 工作台面件取料自所装容器、成品回该容器；联箱工作台取料自相邻六面容器，成品回指定的相邻容器，只能手动 |
| `fields.records`、`merge`、`list_max` | 样本过滤卡记录容器内现有物品种类，可合并追加；大过滤卡名单 36 项 |
| `fields.recover_stacks`、`recover_ms`、`confirm_each_kind` | 弃物槽：手动投入即销毁，逐次确认；最近 10 件在 60,000 毫秒内可取回 |
| `fields.shows_total_loss`、`confirm_each_fluid` | 弃液槽：手动倒入即销毁，需确认液种，累计损耗显示 |
| `fields.segment_ml`、`heat`、`face_ml`、`face_interval_ms` | 加压流体条：每段 4,000 毫升、耐高温，抽取面每 500 毫秒最多 2,000 毫升 |
| `fields.read_only`、`pull_once` | 线槽库存面板：只读列出同线号容器物品总量，可点选取出一次 |
| `fields.slots`、`interval_ms`、`range_cells`、`filter_card` | 吸物箱：27 格，每 500 毫秒吸 6 格内掉落物，可插过滤卡，满了停吸 |
| `fields.pick_exit_face`、`round_robin` | 定向管：手选一个出口面，不轮流 |
| `fields.whitelist_max`、`per_pulse_max`、`free_when_no_match` | 过滤抽取管：白名单 9 项，每次一包最多 4 件，不满足名单时不扣动力 |
| `fields.delivers_to_container_only` | 终端管：货物只能投进所接容器，满了停在本段并提示 |
| `fields.kinds`、`capacity`、`code_digits`、`scopes`、`kind_lock` | 同频桶：单品种 4,096 件，三位频码共享，公共与私人范围，品种锁 |
| `fields.strength_min`、`strength_max` | 信号输入口、输出口：0 至 15 |
| `fields.line_add_cells`、`max_per_console` | 挂线中继：总长再加 64 格，一台调度台最多 2 个 |
| `fields.plugs`、`named_and_grouped_each` | 接头集束：一格最多 4 个接头，各自命名、编组 |
| `fields.interval_ms`、`packet_items`、`packet_ml`、`delay_ms_per_cell`、`max_cells` | 长途端口与长途管：每 1,000 毫秒一包（16 件或 16,000 毫升），延迟为距离乘 10 毫秒，长途管总长不超过 1,024 格 |
| `fields.binds`、`humans_only`、`range_cells`、`same_zone` | 遥窗：绑定容器后在界面里操作，不接管道；遥取器：同区 64 格内右键打开 |
| `fields.slots`、`front_icons`、`upgrade_path` | 展示箱：24 格，正面显示前 9 种物品图标，无升级路径 |
| `fields.slots`、`blast_intact`、`capacity_ml`、`heat`、`links_other_models` | 防爆柜 54 格；防爆罐 36,000 毫升、耐中温；被爆炸波及时完好不散落；防爆罐不与别的型号连罐 |
| `tier`、`fields.groups`、`capacity`、`release_per_second` | 缓冲箱：容量 1、2、4、9 组（每组 64 件），每秒放出 4、8、16、32 件 |
| `fields.packet_max`、`pulls_what_is_short` | 取回节点：每 1,000 毫秒拉一包最多 4 件，要多少拉多少 |
| `fields.ml_max`、`ordered_destinations`、`speed_kits` | 液体抽送节点：每 1,000 毫秒最多 500 毫升，有序目的地，可插提速件 |
| `fields.used_in`、`used_parts` | 各主件（吸风扇、信号口件、长途核心、防爆板）与其用处 |

规则见 `mw_logistics::logistics_misc_later`；测试分在 `tests/logistics_misc_later.rs` 与 `tests/logistics_misc_later_haul.rs`（单文件不超 300 行）。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 样本过滤卡的名单上限：说明列没有给出，`ListCard::new(cap)` 由调用方传入；大过滤卡取 36。
- 弃物槽的“最近 10 件”：规则按“最近 10 次投入（每次一组物品）”实现，不是 10 个单件，待确认；超过 10 次的最旧记录不可再取回。
- 弃物槽、弃液槽的确认界面：规则只收 `confirmed` 布尔；弃液槽不可取回（说明列没有给）。
- 加压流体条：“其余规则同流体条”，每段流速取与容量相同的毫升每秒（同 `FluidSegment::tier` 的约定），待确认。
- 线槽库存面板：规则只给出总量汇总与取出上限（`panel_totals`、`panel_pull`），线号与容器的对应、点选取出的实际搬运由接线方做。
- 吸物箱：每次拉取的件数没有给出，规则按每 500 毫秒拉范围内全部可放入的掉落物；每格堆叠上限由调用方传入；距离按三轴最大距离。
- 定向管、过滤抽取管、终端管、长途管：管线本体的行为要接入既有管线的扫描与运行（`net`、`pipes`），不在本模块内；过滤抽取管可直接用既有抽取与白名单规则，本模块未重复。
- 同频桶：公共与私人范围按 `(范围, 频码)` 分库存；“计费同同频箱”的计费规则没有给出，规则不含计费。
- 信号输入口与输出口：规则只做 0 至 15 的取值限制（`signal_in`、`signal_out`），程序节点结果的取法与调度台接线由接线方做。
- 挂线中继：以“总长 64 加每个 64”计算，最多 2 个，待与调度台长度规则对齐。
- 长途端口：端口配对方式、长途管直线判定（`straight_distance` 按端口之间的距离）与距离是否含端口自身待确认；对端装不下时货物在途中等待、每秒重试，期间不再发新包，不丢货。
- 遥窗、遥取器：遥接口的窗口额度与耗电没有给出，规则只有绑定与 64 格、同区判断。
- 展示箱、防爆柜、防爆罐：“抗爆规则以工业核心类为准”，爆炸判定不在本包，规则只给出结果 `BlastOutcome`。展示箱容量“与木箱相同”的具体格数按 24 格取值。
- 缓冲箱：按每 250 毫秒一拍放出速率的四分之一；“一进一出”只定义进口与出口各一个，方向由接线方定。
- 取回节点：多个想要的物品按列表顺序、一拍只服务一项；被拒收的货退回第一个供货容器；节点的朝向与取货范围由接线方定。
- 液体抽送节点：提速件沿用抽送节点的减 250 毫秒规则，最多 3 个；被拒收的液体退回来源罐。
- 接线时需要：方块登记（约 25 种方块）、物品登记（卡、盘、零件、遥取器）、既有管线与调度台的接口、`mw-play` 驱动各节点的游戏时间推进、存档与界面。
