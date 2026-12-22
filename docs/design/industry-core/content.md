# 工业核心：详细内容清单

**状态**　提案，待维护者确认。关联任务 #158。本篇是 [材料](materials.md)、[矿床](ore.md)、[结构](structures.md)、[控制板](circuits.md)、[化工](chemistry.md)、[多模式结构](parallel-structures.md)、[培养罐与放射源](culture-and-radiation.md)、[束能窗口](energy-window.md)、[研究](research.md)、[分格储罐](storage-arrays.md)、[流水装配线](assembly-line.md) 各篇以及[决策 0004](../../decisions/0004-progression.md) 的内容汇总：把各篇出现的每种设备、材料、组件和耗材列成表，并补上各篇隐含但未写明的必需条目（每档变体、各形态材料、耗材来源）。它不是 1:1 的外部内容复刻，只列 mw-game 自己需要的东西。全部名称、数值均为自有设计。第二轮按“不漏东西和玩法”的要求做了查漏：补入合金、熔铸、回收、石油与取水、信号自动化、耐火砖原料等缺口（来源列写「查漏」），新增第 14 节「玩法循环」，并在文末列出「有意不做」。第三轮（#205）逐个核对了参考机制的真实内容列表，补入第 15 节的 18 行新条目、第 14.7 节的 16 个新循环与「覆盖核对」，因文件超过 25,000 字节而按内容拆分：本篇保留约定与第 1 至 6 节，第 7 至 13 节见 [content-materials.md](content-materials.md)，第 14 节玩法循环见 [content-loops.md](content-loops.md)，第 15、16 节见 [content-supplement.md](content-supplement.md)，数量汇总、交界与「有意不做」见 [content-notes.md](content-notes.md)。

## 约定

**分册。** 第 7 至 13 节在 [content-materials.md](content-materials.md)，第 14 节在 [content-loops.md](content-loops.md)，第 15 至 16 节在 [content-supplement.md](content-supplement.md)，文末汇总在 [content-notes.md](content-notes.md)。节号不变。

**来源篇列。** 写文件名（去掉 `.md`）表示该篇明确写到；写「补·文件名」表示该篇的机制需要它，但原文没有单列；`0004` 表示来自决策 0004。

**ID 约定。**

- 一律 `base:` 前缀加小写下划线，全局唯一。
- 已登记的 id 原样沿用，标注「已登记」：`workbench`、`furnace`、`chest`、`generator`、`press`、`crusher`、`assembler`、`warehouse`、`tank`、`battery`，线缆 `cable` 与 `cable_t0`…`cable_t7`，物料管 `pipe` 与 `pipe_t0`…`pipe_t7`，流体管 `fluid_pipe` 与 `fluid_pipe_t0`…`fluid_pipe_t7`，`wire`，十种矿石 `ore_*`，矿根 `ore_root_0`…`ore_root_4`，水 `water`，`specialty_*` 三种特产方块。
- 档位后缀沿用 `_t0`…`_t9`：已登记的无后缀机器 id 就是该族的 t1，t2 起加 `_t2`…；新增的设备、结构、组件一律显式带后缀，包括 t1；只有一档的条目不带后缀。t8、t9 保留给后续扩展，本篇不用。
- 材料物品用「形态前缀 + 材料名」：`base:ingot_iron`、`base:plate_copper`。形态前缀与已登记的方块 id（如 `plate`、`wire`、`pipe`）不会冲突，因为材料名总是跟在后面。管形态的前缀用 `tube`，避免与物料管混淆。
- 表中以 `<材料>`、`<矿石>` 等尖括号表示按列表展开的 id，每条的展开数写在档位列的 `×N`。

**档位含义。**

| 档位 | 含义 |
| --- | --- |
| t0 | 手工与无电，首件阶段 |
| t1 至 t3 | 基础、中期，对应稳定生产 |
| t4 至 t7 | 高阶与终局，对应规模供应 |

档位等于供电等级，与 0004 的八级能级一致（t0 至 t7）。材料另有「加工档」0 至 7，只决定熔炼和热加工所需的最低能级，写在材料表里，不用后缀。

---

## 1 机器（单格）

单格设备用于首件和小批量，规模化后由第 2 节的大型结构接手。同一族各档的功能相同，高档靠机壳、控制板和驱动件（见第 9 节）提升工位与超频，规则见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:workbench | 工作台 | t0 | 手工加工与合成，首件路线的起点。已登记 | 0004 |
| base:furnace | 熔炉 | t1–t3 | 直接熔炼矿石为锭，产出炉渣。t1 已登记，t2 起为 `furnace_t2`、`furnace_t3` | ore |
| base:press | 压板机 | t1–t5 | 锭压成板，无损。t1 已登记 | materials |
| base:crusher | 粉碎机 | t1–t5 | 任一形态粉碎成粉与碎粉，也做矿石破碎。t1 已登记 | materials |
| base:lathe_t1 | 车床 | t1–t5 | 1 锭车成 2 杆，无损 | materials |
| base:wire_drawer_t1 | 拉丝机 | t1–t5 | 1 杆拉成 1 线，无损 | materials |
| base:former_t1 | 成型机 | t1–t5 | 3 锭成 1 齿轮，2 锭成 1 管 | materials |
| base:washer_t1 | 洗选机 | t1–t4 | 破碎后的矿石洗选，分出碎粉和尾砂 | ore |
| base:separator_t3 | 尾砂分离机 | t3–t6 | 从尾砂中补收主产物、伴生与痕量成分 | ore |
| base:assembler | 装配机 | t1–t7 | 用机壳、控制板、功能件和线缆装配设备与组件。t1 已登记 | materials |
| base:still_t1 | 小型蒸馏釜 | t1 | 一次只取一种馏分，其余存为塔底残油，化工首件 | chemistry |
| base:drill_t1 | 矿根钻机 | t1–t3 | 放在矿根上按固定序列持续出矿，一级每 10 秒、二级每 5 秒、三级每 2.5 秒 1 块 | ore |
| base:cooling_rack | 冷却架 | t0 | 无需供电，每块热锭冷却 60 秒，首件路线 | structures |
| base:cooler_t2 | 冷却器 | t2–t4 | 每块热锭 5 秒、耗 30 毫升冷却液，产出温水 | structures |
| base:alloyer_t1 | 合金炉 | t1–t5 | 按比例把两三种粉或锭混成合金，投入微份等于产出微份，无损；手工混粉可在工作台完成，量产靠它 | 查漏 |
| base:melter_t2 | 熔化机 | t2–t5 | 任一可熔形态熔成同量的熔融流体，供铸造和合金使用 | 查漏 |
| base:caster_t2 | 铸造机 | t2–t5 | 熔融流体按目标形态铸成锭、板、杆、齿轮或管，无损 | 查漏 |
| base:electrolyzer_t1 | 电解槽 | t1–t4 | 水分解为氢和氧，体积按声明换算，裂解的氢和氧来源 | 查漏 |
| base:recycler_t2 | 回收机 | t2–t5 | 拆解不要的中间件与成品，按材料返还粉与碎粉，返还量按配方微份减去声明的拆解损耗 | 查漏 |
| base:pump_rig_t1 | 抽油机 | t1–t3 | 放在油田块上按固定序列持续抽出原油，速率分三级，规则同钻机 | 查漏 |
| base:water_pump_t1 | 抽水机 | t1–t4 | 从水源块持续抽水，供洗选、冷却和电解，无水源块时不工作 | 查漏 |
| base:generator | 发电机 | t1 | 基础发电。已登记，其余发电设备见发电类 | 0004 |
| base:battery | 电池 | t1 | 小型储能。已登记，储能阵列见发电类 | 0004 |

## 2 多方块结构与部件

结构按蓝图成形，规则见 structures：事件触发检查、缺格列表、失效保留进度。一座结构由控制器、外壳、端口和专用部件组成。

### 2.1 结构控制器

控制器的档位表示该结构可达的供电等级范围。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:smelter_controller_t1 | 冶炼炉控制器 | t1–t4 | 管炉温、炉衬、工位（3 至 7 节炉膛），负责高温冶炼 | structures |
| base:forming_controller_t2 | 成型族控制器 | t2–t6 | 一座结构换模覆盖压板、车削、拉丝、成型四种工艺 | parallel-structures |
| base:foundry_controller_t3 | 铸造族控制器 | t3–t6 | 一座结构换模覆盖熔化、合金、铸造三种工艺，与成型族并列 | 查漏 |
| base:ore_complex_controller_t2 | 选矿族控制器 | t2–t6 | 换模覆盖破碎、洗选、尾砂分离 | parallel-structures |
| base:chem_controller_t2 | 化工族控制器 | t2–t6 | 换模覆盖反应与两档裂解，管催化床 | chemistry |
| base:tower_controller_t2 | 分馏塔控制器 | t2–t5 | 按塔层数收集前 k 种馏分，余量成塔底残油 | chemistry |
| base:assembly_line_controller_t3 | 装配线控制器 | t3–t7 | 分段流水，缺料只卡一段 | assembly-line |
| base:server_room_controller_t2 | 机房控制器 | t2–t5 | 产出算力，冷却不足只停产不损坏 | research |
| base:culture_controller_t2 | 培养罐控制器 | t2–t4 | 管接种、菌群翻倍、断供减半与批产量 | culture-and-radiation |
| base:compartment_tank_controller_t1 | 分格储罐控制器 | t1–t4 | 每格一种流体，预留时绑定格子 | storage-arrays |
| base:beam_controller_t4 | 束能腔控制器 | t4–t7 | 管束能窗口与加速器，窗口内才推进 | energy-window |

### 2.2 外壳与端口

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:shell_t1 | 结构外壳 | t1–t7 | 蓝图的外壳格，档位限制结构可达的供电等级 | structures |
| base:port_item_in | 物料入口 | — | 结构的物料输入端口 | structures |
| base:port_item_out | 物料出口 | — | 结构的物料输出端口，默认保护输出 | structures |
| base:port_fluid_in_t1 | 流体入口 | t1–t7 | 流体输入端口，每秒吞吐随流体件档位 | structures |
| base:port_fluid_out_t1 | 流体出口 | t1–t7 | 流体输出端口，每个馏分一个出口 | structures |
| base:port_energy_t1 | 能量口 | t1–t7 | 每个口按输入面检查供电等级与过压 | structures |
| base:port_supply | 耗材口 | — | 接收耐火砖、催化剂等耗材，缺料写进订单原因 | structures |
| base:port_exhaust | 排放口 | — | 输出烟尘等副产物，满了就不开新批 | structures |
| base:port_signal | 信号口 | — | 把结构状态（运行、缺料、满仓、停机）送上信号线，也可接收开关信号 | 查漏 |

### 2.3 结构专用部件

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:smelter_chamber | 炉膛节 | — | 冶炼炉可伸缩段，3 节 1 工位，每多 2 节加 1 工位，7 节 3 工位 | structures |
| base:tower_layer | 塔层 | — | 分馏塔每层多分出一种馏分，至多 5 层 | chemistry |
| base:catalyst_bed | 催化床 | — | 化工结构内的床层，每 50 批从耗材口扣 1 份催化剂 | chemistry |
| base:cleanroom_panel | 洁净壁板 | — | 洁净车间的密封围壁 | circuits |
| base:cleanroom_door | 洁净门 | — | 开门瞬间洁净度降到 70 | circuits |
| base:compute_rack | 算力机柜 | — | 机房的算力来源，一座一级机房每秒 100 算力 | research |
| base:line_segment | 装配段 | — | 流水线的一段，自带本段输入口，同一时刻只容纳一批 | assembly-line |
| base:tank_cell_t1 | 储罐格 | t1–t4 | 分格储罐的一格，一级 100,000 毫升，只存一种流体 | storage-arrays |
| base:source_chamber | 放射源仓 | — | 放入多根源棒，按各自半衰期整段减半，累计辐射强度 | culture-and-radiation |

## 3 线缆、管线与信号线

线缆和管道的档位只是约束，更换线缆不会自动升高供电等级，见 0004 第 2 节。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:cable | 线缆（通用） | — | 无档位的基础线缆。已登记 | 0004 |
| base:cable_t0 | 线缆 | t0–t7 | 每档一种，额定等级与输送上限随档位。已登记，展开为 `cable_t0` 至 `cable_t7` | 0004 |
| base:pipe | 物料管（通用） | — | 无档位的基础物料管。已登记 | 0004 |
| base:pipe_t0 | 物料管 | t0–t7 | 运送固体物料，每档吞吐不同。已登记 | 0004 |
| base:fluid_pipe | 流体管（通用） | — | 无档位的基础流体管。已登记 | 0004 |
| base:fluid_pipe_t0 | 流体管 | t0–t7 | 运送流体，每档吞吐与耐温不同。已登记 | chemistry |
| base:wire | 信号线 | — | 细导线，传递开关与状态信号，不输能。已登记 | 0004 |

## 4 终端与控制

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:order_terminal_t1 | 订单终端 | t1 | 下单、预览首批与整单交期、峰值功率和能耗，显示卡点原因 | 0004 |
| base:research_bench_t3 | 研究台 | t3 | 放样品扫描，消耗算力，完成后按存档永久解锁配方 | research |
| base:blueprint_blank | 空白蓝图 | — | 记录一种结构的外壳格、端口与伸缩段 | structures |
| base:blueprint_<结构> | 结构蓝图 | —（×11） | 每种结构一张，对应第 2.1 节的 11 种控制器，可在世界中投影预览 | structures |
| base:signal_switch | 信号开关 | — | 手动或定时在信号线上发出开、关信号，用来暂停产线或开关加速器 | 查漏 |
| base:sensor_stock | 库存传感器 | — | 读箱子、仓库或储罐的库存，高于或低于设定值时在信号线上发信号 | 查漏 |
| base:status_lamp | 状态灯 | — | 随信号线颜色显示运行、缺料、满仓、停机，远看就能巡视产线 | 查漏 |

## 5 升级与插件

升级件可在设备空闲时换装；有在制批次时挂起，最后一批完工后再换，规则见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:liner_t1 | 炉衬 | t1–t3 | 决定冶炼炉最高温度 2,000、3,000、4,500 度，每层支撑 20 批 | structures |
| base:filter_t1 | 过滤器 | t1–t3 | 决定洁净度上限 95、99、100 | circuits |
| base:accelerator_t1 | 加速器 | t1–t3 | 束能每秒净增 50 起，耗能每秒 30 起，高档增速更快 | energy-window |
| base:regulator | 内置调节器 | — | 束能不高于下阈值时开、不低于上阈值时关，阈值可在窗口内设定 | energy-window |
| base:scrubber | 净化器 | — | 装在排放口上，把烟尘自动再处理成碳粉送回仓库，省去手工回收 | 查漏 |

## 6 存储与介质

大宗仓储、物流网络和单液库归[物流类](../logistics/README.md)，这里只列工业线直接用到的。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:chest | 箱子 | t1 | 基础物料暂存。已登记 | 0004 |
| base:warehouse | 基地仓库 | t1 | 基地级公共库存，缺料补齐时从这里取。已登记 | structures |
| base:tank | 储罐 | t1 | 单液储存。已登记，每档容量见物流类 | chemistry |
| base:bucket | 桶 | t0 | 手持流体容器，只用于首件和应急，量产走管道 | chemistry |

分格储罐的储罐格见第 2.3 节，源棒与放射源仓见第 2.3 节和第 11 节。

## 7 厂房设备

围合厂房（成形与洁净度见 [电路篇](circuits.md) 第 2 节）专用的部件。厂内设备条件不满足时不开工。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_wafer | 晶圆厂终端 | — | 围合厂房的终端，成形后按洁净度开工 | circuits |
| base:plant_filter_t1 | 厂房过滤单元 | t1–t3 | 嵌在外壳里提供风量，等级决定洁净度上限 95、99、100 | circuits |
| base:wafer_saw_t5 | 晶圆切割机 | t5–t7 | 厂房内设备，硅棒切成对应代的晶片 | circuits |
| base:wafer_stepper_t5 | 光刻机 | t5–t7 | 厂房内设备，晶片与蒸馏水制芯片，良率随洁净度 | circuits |
| base:plant_wall | 厂房墙板 | — | 厂房外壳墙板，各类大型厂房通用 | circuits |
| base:plant_roof | 厂房屋面板 | — | 厂房外壳屋面，各类大型厂房通用 | circuits |
| base:plant_window_band | 厂房带形窗 | — | 透光的厂房外壳，各类大型厂房通用 | circuits |
| base:plant_column | 厂房钢柱 | — | 厂房外壳钢柱，各类大型厂房通用 | circuits |
| base:plant_truss | 厂房钢桁架 | — | 厂房外壳桁架，各类大型厂房通用 | circuits |
| base:plant_siding | 波形钢墙板 | — | 重工厂房外壳 | circuits |
| base:plant_glass | 厂房玻璃幕墙 | — | 通透的厂房外壳 | circuits |
| base:plant_housing | 设备白壳 | — | 厂房设备的外罩 | circuits |
| base:hot_steel | 红热钢坯 | — | 刚出连铸机的钢坯，会发光 | circuits |
| base:cooling_steel | 降温钢坯 | — | 轧制后慢慢变暗的钢坯 | circuits |
| base:plant_terminal_steel | 炼钢厂房终端 | — | 围合厂房的终端，排风够了就开工 | circuits |
| base:plant_terminal_reactor | 反应堆厂房终端 | — | 围合反应堆厂房的终端，封闭且排风够时大堆芯才能开满 | circuits |
| base:plant_exhaust | 厂房排风扇 | — | 嵌在外壳里排走热气和烟尘 | circuits |
| base:steel_coke_oven_t3 | 焦炉 | t3 | 厂房内设备，煤炼成焦炭，同时出煤气 | circuits |
| base:steel_blast_furnace_t3 | 高炉 | t3 | 厂房内设备，铁矿和焦炭炼成铁水，出炉渣和煤气 | circuits |
| base:steel_converter_t3 | 转炉 | t3 | 厂房内设备，铁水吹氧炼成钢水 | circuits |
| base:steel_strand_caster_t3 | 连铸机 | t3 | 厂房内设备，钢水连续浇成钢锭 | circuits |
| base:steel_rolling_mill_t3 | 热轧机 | t3 | 厂房内设备，钢锭轧成钢板 | circuits |
| base:plant_terminal_refinery | 炼化厂房终端 | — | 围合厂房的终端，排风够了就开工 | circuits |
| base:refinery_atmos_tower_t4 | 常压塔 | t4 | 厂房内设备，原油分成轻气、石脑油、轻油和塔底残油 | circuits |
| base:refinery_vacuum_tower_t4 | 减压塔 | t4 | 厂房内设备，塔底残油再分出重油和沥青 | circuits |
| base:refinery_cracker_t4 | 裂解炉 | t4 | 厂房内设备，重油加氢裂解成轻油 | circuits |
| base:refinery_reformer_t4 | 重整反应器 | t4 | 厂房内设备，石脑油重整成燃料油，顺带出氢 | circuits |
| base:refinery_polymerizer_t4 | 聚合釜 | t4 | 厂房内设备，轻气加催化剂聚合成塑料板 | circuits |
| base:refinery_flare_t4 | 火炬 | t4 | 厂房内设备，烧掉用不完的轻气 | circuits |
| base:refinery_rubber_reactor_t4 | 橡胶反应釜 | t4 | 厂房内设备，石脑油加硫粉聚合硫化成橡胶板 | circuits |
| base:refinery_extractor_t4 | 抽提塔 | t4 | 厂房内设备，从石脑油里抽出溶剂药液 | circuits |
| base:refinery_paint_mixer_t4 | 调漆机 | t4 | 厂房内设备，溶剂加石英粉调成白色涂料 | circuits |
| base:crystal_puller_t5 | 单晶炉 | t5 | 厂房内设备，沙和氢气拉成硅晶锭 | circuits |
| base:wafer_cleaner_t5 | 晶圆清洗台 | t5 | 厂房内设备，用蒸馏水洗净原片 | circuits |
| base:wafer_implanter_t5 | 掺杂机 | t5 | 厂房内设备，往净片里打入杂质 | circuits |
| base:film_coater_t5 | 镀膜机 | t5 | 厂房内设备，通氧给掺杂片长一层膜 | circuits |
| base:wafer_etcher_t5 | 刻蚀机 | t5 | 厂房内设备，刻出电路并切成裸片 | circuits |
| base:wafer_etcher_t6 | 刻蚀机 | t6 | 厂房内设备，刻出电路并切成裸片 | circuits |
| base:wafer_etcher_t7 | 刻蚀机 | t7 | 厂房内设备，刻出电路并切成裸片 | circuits |
| base:plant_terminal_pack | 封装厂终端 | — | 围合厂房的终端，洁净度达标就开工 | circuits |
| base:frame_stamper_t5 | 冲框机 | t5 | 厂房内设备，铜板冲成引线框 | circuits |
| base:die_bonder_t5 | 贴片机 | t5 | 厂房内设备，把裸片焊到引线框上 | circuits |
| base:wire_bonder_t5 | 键合机 | t5 | 厂房内设备，用铜线连上裸片和引脚 | circuits |
| base:mold_press_t5 | 塑封压机 | t5 | 厂房内设备，用石脑油和沙压出外壳 | circuits |
| base:trim_tester_t5 | 切筋测试机 | t5 | 厂房内设备，切开引线框并逐枚测试 | circuits |
| base:flip_bonder_t6 | 倒装机 | t6 | 厂房内设备，裸片翻面直接焊上，省去打线 | circuits |
| base:stack_bonder_t7 | 叠层机 | t7 | 厂房内设备，两枚裸片叠成一枚成品 | circuits |

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
