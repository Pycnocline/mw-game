# 电力类内容清单

**状态**　提案，待维护者确认。关联任务 #159。

本清单列出电力类设计（发电、储能、输电、监控）需要的全部内容：设备、结构部件、材料、组件、燃料与耗材、工具和装饰方块。它不是 1:1 复制任何参考，而是按本目录各篇的原创设计，逐篇核对后给出“我们需要的”完整清单，并补上设计隐含但没写出的必需内容（例如每档的变体、线缆各档、各形态材料、耗材）。每行的“来源篇”指出出处；来源写成“隐含（某篇）”的，是该篇没有明说、但实现或玩法必然需要的条目，需要维护者确认。

## 约定

- **ID**：全部形如 `base:xxx`，小写下划线，全局唯一。下表的“id”列省略了 `base:` 前缀。已登记的 id 原样沿用：`base:generator`、`base:battery`、`base:cable`、`base:cable_t0` 到 `base:cable_t7`、`base:tank`、`base:fluid_pipe_t0` 到 `_t7`、`base:water`、`base:ore_coal`。
- **档位后缀**：`_t0` 到 `_t9`。本类的档位就是能级 0 到 7，`_tN` 的 N 是该物的能级（结构类取其发电口或外壳的能级）。不分档的物品没有后缀，档位栏写“—”。材料矩阵里的档位栏是材料的加工档。
- **一行一个 id**：同类按档位成组，每档一行。口和材料形态用矩阵压缩，规则写在各节前面，数量按展开后的 id 计入汇总。
- **档位栏**：写一个数字表示该条目的能级，写“a–b”表示可用的能级范围，“—”表示不分档。
- **来源篇**：对应本目录文件名，材料、组件对应 `../industry-core/materials.md`。来源写成“查漏（某篇）”的，是第二轮查漏补入的条目，同样需要维护者确认。
- **材料归属**：材料以 `../industry-core/materials.md` 及工业核心内容清单为准。本文件只登记电力专用的材料与形态，通用材料用交叉引用代替，不重复列 id。
- **数值**：只抄本目录各篇已经定下的数值，没有定下的写“待定”。

## 1. 发电机（单方块）

沿用已登记 id：`base:generator`。同一机型按档位成组，`_tN` 的 N 是它的能级。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `generator` | 燃烧发电机 | 1 | 烧液体燃料，输出上限 30，效率 60%，首台电源（沿用已登记 id） | fuel-generators.md |
| `generator_t2` | 二级燃烧发电机 | 2 | 烧液体燃料，输出上限 90，效率 60% | fuel-generators.md |
| `gas_generator_t1` | 燃气发电机 | 1 | 烧气体燃料，输出上限 30，效率 60% | fuel-generators.md |
| `gas_generator_t2` | 二级燃气发电机 | 2 | 气体版的二级机型，输出上限 90 | 隐含（fuel-generators.md） |
| `steam_engine_t0` | 蒸汽机 | 0 | 每 4 毫升蒸汽换 1 单位，额定 10 单位/秒，手工时期唯一电源转换件 | steam-boilers.md |
| `incinerator_t1` | 焚烧炉 | 1 | 烧可燃废料，输出上限 30，效率 40%，每 10 份固体废料出 1 份灰 | waste-to-power.md |
| `solar_panel_t1` | 一级光伏板 | 1 | 峰值 6 单位/秒，白天发电，夜里为 0 | solar.md |
| `solar_panel_t2` | 二级光伏板 | 2 | 峰值 24 单位/秒，由 4 块一级板加控制板合成 | solar.md |
| `solar_panel_t3` | 三级光伏板 | 3 | 峰值 96 单位/秒，由 4 块二级板加控制板合成 | solar.md |
| `wind_hub` | 风机机舱 | 0–2 | 装转子叶片的风机本体，输出能级随叶片，高度、遮挡和天气决定出力 | kinetic-renewables.md |
| `waterwheel_t0` | 木水轮 | 0 | 每格流水 0.5 单位/秒，额定 4.5 | kinetic-renewables.md |
| `waterwheel_t1` | 金属水轮 | 1 | 每格流水 1.5 单位/秒，额定 13.5 | kinetic-renewables.md |
| `geothermal_well_t1` | 地热井 | 1 | 只能建在热源区上，固定输出 30，每处热源最多 4 口 | kinetic-renewables.md |
| `geothermal_vent` | 地热热源区 | — | 世界生成的稀有地形方块，不可合成，限制地热井选址 | 隐含（kinetic-renewables.md） |
| `hand_crank_t0` | 手摇发电机 | 0 | 玩家站在旁边手动转动，短时间给能级 0 设备供电，输出待定；解决“没有电就造不出第一台设备”的冷启动 | 查漏（steam-boilers.md） |
| `solar_boiler_t0` | 日照锅炉 | 0 | 白天用阳光把水变蒸汽，夜里产汽为 0，不烧燃料；水垢积累后产汽下降，需要除垢；产汽量待定 | 查漏（solar.md、steam-boilers.md） |
| `decay_generator_t1` | 衰变热电池 | 1 | 吃衰变芯块，输出随芯块强度按半衰期阶梯下降，上限 30；不需要补给，适合偏远据点；系数待定 | 查漏（fission-core.md、industry-core/culture-and-radiation.md） |

## 2. 锅炉与蒸汽

蒸汽只是一种流体，锅炉负责产汽，蒸汽机或汽轮机负责转成能量。水沿用 `base:water`，冷凝水回到同一种水。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `boiler_small_t0` | 小锅炉 | 0 | 单方块，额定产汽 20 毫升/秒，效率 50%，需 100 秒升温 | steam-boilers.md |
| `boiler_brick_controller_t2` | 砖砌锅炉控制器 | 2 | 大型结构控制器，2 至 9 块火箱，效率 75% | steam-boilers.md |
| `boiler_firebox_t2` | 锅炉火箱 | 2 | 砖砌锅炉的燃烧单元，每块满热度产汽 60 毫升/秒、燃料热功率 40 | steam-boilers.md |
| `boiler_water_tank_t2` | 锅炉水箱 | 2 | 砖砌锅炉的配套水箱，数量与火箱相等 | steam-boilers.md |
| `steam` | 蒸汽 | — | 流体，毫升计，锅炉产出，蒸汽机和汽轮机消耗 | steam-boilers.md |
| `steam_tank_t0` | 蒸汽罐 | 0 | 蒸汽专用储罐，初始容量 10,000 毫升；与通用储罐 `base:tank` 的关系见备注 | 隐含（steam-boilers.md） |
| `water_pump_t0` | 取水机 | 0 | 贴着水面把水抽进相邻储罐或管道，给锅炉和蒸汽循环补水；能级 0 版可由手摇或蒸汽机驱动；速率待定 | 查漏（steam-boilers.md） |

## 3. 大型结构：控制器与专用部件

大型结构的通用规则（控制器、外壳、口、失效暂停）由其他篇目负责。本节登记各电力结构自己的控制器和专用部件。通用外壳与能量口见下一节。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `turbine_controller_t3` | 大型汽轮机控制器 | 3 | 大型结构控制器，装叶轮，按进汽阀和负载抽汽 | large-turbines.md |
| `turbine_steam_inlet_t3` | 汽轮机进汽口 | 3 | 蒸汽进入口，进汽罐缓冲，满罐时上游节流 | large-turbines.md |
| `turbine_condensate_outlet_t3` | 汽轮机冷凝水出口 | 3 | 每进 10 毫升汽排 9 毫升水，水仓满时少进汽 | large-turbines.md |
| `turbine_rotor_mount_t3` | 叶轮座 | 3 | 安装并更换叶轮的部件，更换同一时刻生效 | 隐含（large-turbines.md） |
| `rotor_feeder_t3` | 叶轮自动供给口 | 3 | 物流接口：从相邻容器取叶轮，寿命耗尽后自动换装，不停机；叶轮更换的自动化形态 | 查漏（large-turbines.md） |
| `steam_valve_t3` | 进汽阀 | 3 | 设定进汽量 0 至 1.5F，默认 F；可由界面调节的功能方块 | large-turbines.md |
| `combustion_chamber_controller_t3` | 大型燃烧室控制器 | 3 | 大型结构，液体、气体燃料，每个发电口 270，效率 80% | fuel-generators.md |
| `combustion_chamber_liner_t3` | 燃烧室内衬 | 3 | 大型燃烧室的耐热内衬方块 | 隐含（fuel-generators.md） |
| `incinerator_large_controller_t3` | 大型焚烧炉控制器 | 3 | 大型结构，每个发电口 270，效率 55% | waste-to-power.md |
| `incinerator_large_liner_t3` | 大型焚烧炉内衬 | 3 | 耐火砖内衬，沿用大型结构篇 | waste-to-power.md |
| `fission_core_controller_t3` | 裂变堆芯控制器 | 3 | 5×5 格子，发电口能级 3，堆壳容量 9,600 热 | fission-core.md |
| `fission_fuel_rod` | 裂变燃料棒 | 3 | 基础发电 20、发热 12，可满功率运行 7,200 秒 | fission-core.md |
| `fission_moderator` | 慢化块 | 3 | 相邻燃料棒发电加 25%，自身不发热 | fission-core.md |
| `fission_heat_sink` | 散热片 | 3 | 每秒最多吸收 10 热，不耗损 | fission-core.md |
| `fission_core_casing_t3` | 堆芯堆壳 | 3 | 承载 5×5 格子的外壳，热量累计在堆壳上 | fission-core.md |
| `fission_rod_port` | 燃料棒接口 | 3 | 物流存取燃料棒与乏燃料棒的接口 | 隐含（fission-core.md） |
| `enriched_reactor_controller_t4` | 富集燃料堆控制器 | 4 | 大型结构，3 个能级 4 发电口，共 2,430，按需燃烧 | enriched-fuel-reactor.md |
| `enriched_reactor_casing_t4` | 富集燃料堆堆壳 | 4 | 反应堆外壳方块 | enriched-fuel-reactor.md |
| `reactor_coolant_port_t4` | 冷却液口 | 4 | 每输出 100 单位耗 1 毫升冷却液 | enriched-fuel-reactor.md |
| `reactor_booster_port_t4` | 增益液口 | 4 | 可选，每毫升燃料多耗 0.1 毫升增益液，多发 50% | enriched-fuel-reactor.md |
| `reactor_waste_port_t4` | 废液口 | 4 | 排出惰性废液，废液仓满时燃烧受限 | enriched-fuel-reactor.md |
| `fusion_ring_controller_t5` | 一代聚变环控制器 | 5 | 启动能量 2,000,000，缓冲 2,200,000，维持 2,000 | fusion.md |
| `fusion_ring_controller_t6` | 二代聚变环控制器 | 6 | 启动能量 20,000,000，缓冲 22,000,000，维持 6,000 | fusion.md |
| `fusion_ring_controller_t7` | 三代聚变环控制器 | 7 | 启动能量 200,000,000，缓冲 220,000,000，维持 18,000 | fusion.md |
| `fusion_ring_segment_t5` | 一代环体段 | 5 | 环形结构的主体方块 | fusion.md |
| `fusion_ring_segment_t6` | 二代环体段 | 6 | 同上，二代 | fusion.md |
| `fusion_ring_segment_t7` | 三代环体段 | 7 | 同上，三代 | fusion.md |
| `fusion_magnet_t5` | 一代约束磁体 | 5 | 环形结构的约束部件，由超导线圈制成 | 隐含（fusion.md） |
| `fusion_magnet_t6` | 二代约束磁体 | 6 | 同上，二代 | 隐含（fusion.md） |
| `fusion_magnet_t7` | 三代约束磁体 | 7 | 同上，三代 | 隐含（fusion.md） |
| `fusion_fuel_port_t5` | 聚变料入口 | 5–7 | 输入甲、乙两种聚变料的流体口 | fusion.md |
| `fusion_plasma_port_t5` | 等离子出口 | 5–7 | 输出高温等离子的流体口 | fusion.md |
| `plasma_turbine_controller_t5` | 等离子涡轮控制器 | 5 | 发电口宽 2，上限 4,860，每毫升等离子值 800，效率 90% | fusion.md |
| `plasma_turbine_casing_t5` | 等离子涡轮外壳 | 5 | 等离子涡轮的外壳方块 | 隐含（fusion.md） |
| `pumped_station_controller_t2` | 抽水蓄能站控制器 | 2 | 记录上水库水量、高差和储能，往返效率可显示 | pumped-storage.md |
| `pump_unit_t2` | 抽水机组 | 2 | 能量口上限 90，效率 80%，耗 90 存 72 | pumped-storage.md |
| `turbine_unit_t2` | 水轮发电机组 | 2 | 能量口上限 90，效率 90%，取 100 出 90 | pumped-storage.md |
| `pump_unit_large_t4` | 大型抽水机组 | 4 | 能量口上限 810，效率 85% | pumped-storage.md |
| `turbine_unit_large_t4` | 大型水轮发电机组 | 4 | 能量口上限 810，效率 92% | pumped-storage.md |
| `reservoir_gauge` | 水库水位计 | — | 贴在上水库边缘，显示水量、高差、储能和最大储能 | pumped-storage.md |
| `reservoir_intake` | 下水源取水口 | — | 标记下水源水面，计算高差 | 隐含（pumped-storage.md） |
| `dam_wall_block` | 坝体方块 | — | 围出上水库的结构方块，水面仅作显示不溢出 | 隐含（pumped-storage.md） |
| `storage_array_controller` | 储能阵列控制器 | 3–7 | 大型结构控制器，所有单元共用一个能量池 | energy-storage.md |
| `array_cell_t3` | 一代储能单元 | 3 | 容量 2,000,000，自放电 1 单位/秒，最低外壳等级 3 | energy-storage.md |
| `array_cell_t5` | 二代储能单元 | 5 | 容量 20,000,000，自放电 5 单位/秒，最低外壳等级 5 | energy-storage.md |
| `array_cell_t7` | 三代储能单元 | 7 | 容量 200,000,000，自放电 20 单位/秒，最低外壳等级 7 | energy-storage.md |

## 4. 通用外壳与能量口

外壳按能级 0 至 7 各一种。能量口按能级 1 至 7、宽度 1、2、4 组合，id 规则 `base:energy_port_t{能级}_w{宽度}`。能级 0 的设备用设备自带的口，不单列能量口。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `structure_shell_t0` | 0 级结构外壳 | 0 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t1` | 1 级结构外壳 | 1 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t2` | 2 级结构外壳 | 2 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t3` | 3 级结构外壳 | 3 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `structure_shell_t4` | 4 级结构外壳 | 4 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t5` | 5 级结构外壳 | 5 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `structure_shell_t6` | 6 级结构外壳 | 6 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | 隐含（energy-storage.md） |
| `structure_shell_t7` | 7 级结构外壳 | 7 | 大型电力结构的通用外壳，等级限制可装的储能单元和部件 | energy-storage.md |
| `energy_port_t1_w1` | 1 级能量口（宽 1） | 1 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t1_w2` | 1 级能量口（宽 2） | 1 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t1_w4` | 1 级能量口（宽 4） | 1 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t2_w1` | 2 级能量口（宽 1） | 2 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t2_w2` | 2 级能量口（宽 2） | 2 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t2_w4` | 2 级能量口（宽 4） | 2 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t3_w1` | 3 级能量口（宽 1） | 3 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t3_w2` | 3 级能量口（宽 2） | 3 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t3_w4` | 3 级能量口（宽 4） | 3 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t4_w1` | 4 级能量口（宽 1） | 4 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t4_w2` | 4 级能量口（宽 2） | 4 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t4_w4` | 4 级能量口（宽 4） | 4 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t5_w1` | 5 级能量口（宽 1） | 5 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t5_w2` | 5 级能量口（宽 2） | 5 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t5_w4` | 5 级能量口（宽 4） | 5 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t6_w1` | 6 级能量口（宽 1） | 6 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t6_w2` | 6 级能量口（宽 2） | 6 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t6_w4` | 6 级能量口（宽 4） | 6 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |
| `energy_port_t7_w1` | 7 级能量口（宽 1） | 7 | 输送上限 = 该级额定功率 × 1，只连一个电网段 | README.md |
| `energy_port_t7_w2` | 7 级能量口（宽 2） | 7 | 输送上限 = 该级额定功率 × 2，只连一个电网段 | long-range-transmission.md |
| `energy_port_t7_w4` | 7 级能量口（宽 4） | 7 | 输送上限 = 该级额定功率 × 4，只连一个电网段 | long-range-transmission.md |

## 5. 叶轮与叶片

叶轮和叶片是会磨损的消耗件。叶轮寿命耗尽后效率减半，不停机；叶片遇强风自动顺桨，不损坏。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `turbine_rotor_iron` | 铁叶轮 | 2 | 最佳流量 200，峰值效率 70%，寿命 20 小时 | large-turbines.md |
| `turbine_rotor_steel` | 钢叶轮 | 3 | 最佳流量 400，峰值效率 80%，寿命 40 小时 | large-turbines.md |
| `turbine_rotor_titanium` | 钛合金叶轮 | 4 | 最佳流量 800，峰值效率 85%，寿命 80 小时 | large-turbines.md |
| `turbine_rotor_refractory` | 难熔合金叶轮 | 5 | 最佳流量 1,600，峰值效率 90%，寿命 160 小时 | large-turbines.md |
| `blade_wood` | 木叶片 | 0 | 风机叶片，额定 8，空域半径 4 | kinetic-renewables.md |
| `blade_metal` | 金属叶片 | 1 | 风机叶片，额定 24，空域半径 6 | kinetic-renewables.md |
| `blade_composite` | 复合叶片 | 2 | 风机叶片，额定 72，空域半径 8 | kinetic-renewables.md |
| `wind_tower_segment` | 风机塔架段 | — | 抬高机舱以提高高度项，也是视觉塔身 | 隐含（kinetic-renewables.md） |

## 6. 储能

大型储能阵列见“大型结构”一节。本节是单方块储能、手持电池和配方部件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `battery` | 一级储能柜 | 1 | 容量 50,000，能量口宽 1（沿用已登记 id） | energy-storage.md |
| `battery_t2` | 二级储能柜 | 2 | 容量 400,000，能量口宽 1 | energy-storage.md |
| `battery_t3` | 三级储能柜 | 3 | 容量 3,000,000，能量口宽 2 | energy-storage.md |
| `battery_charge_slot` | 储能柜充电槽 | — | 柜内插槽，给手持电池从柜内存量充电，不占能量口 | energy-storage.md |
| `cell_t1` | 一级电池 | 1 | 手持电池，容量 2,000 | energy-storage.md |
| `cell_t2` | 二级电池 | 2 | 手持电池，容量 16,000 | energy-storage.md |
| `cell_t3` | 三级电池 | 3 | 手持电池，容量 120,000 | energy-storage.md |
| `cell_t1_empty` | 一级电池（空） | 1 | 空电池，放进充电垫充成同级满电池（容量 2,000） | energy-storage.md |
| `cell_t2_empty` | 二级电池（空） | 2 | 空电池，放进充电垫充成同级满电池（容量 16,000） | energy-storage.md |
| `cell_t3_empty` | 三级电池（空） | 3 | 空电池，放进充电垫充成同级满电池（容量 120,000） | energy-storage.md |
| `battery_pack_t1` | 一级电池组 | 1 | 储能柜配方部件，一级柜用 4 个 | energy-storage.md |
| `battery_pack_t2` | 二级电池组 | 2 | 储能柜配方部件，二级柜用 8 个 | energy-storage.md |
| `capacitor_pack_t3` | 三级电容组 | 3 | 三级储能柜配方部件，用 8 个 | energy-storage.md |
| `charge_priority_controller` | 出力优先级调节器 | — | 给单个电源或储能设置出力优先级，默认值见储能篇 | 隐含（energy-storage.md） |

## 7. 变压、线缆与长距离输电

线缆 id 沿用已登记的 `base:cable_t0` 到 `base:cable_t7`。并排铺 2 根或 4 根是放置方式，不是新物品。流体管道 `base:fluid_pipe_t0` 到 `_t7` 归化工和物流类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `cable_t0` | 细线缆 | 0 | 额定能级 0 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t1` | 粗铜线 | 1 | 容量 60，导电金属线 2 根加绝缘层 | grid-transmission.md |
| `cable_t2` | 包覆铝线 | 2 | 容量 240，导电金属线 2 根加聚合物板 | grid-transmission.md |
| `cable_t3` | 合金线 | 3 | 容量 900，高导合金线 4 根加聚合物管 | grid-transmission.md |
| `cable_t4` | 高压合金线 | 4 | 额定能级 4 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t5` | 超导线 | 5 | 容量 9,000，超导线芯加冷却套 | grid-transmission.md |
| `cable_t6` | 低温超导线 | 6 | 额定能级 6 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable_t7` | 高能超导线 | 7 | 额定能级 7 的线缆，容量待定（沿用已登记 id） | 隐含（grid-transmission.md） |
| `cable` | 通用线缆 | 0 | 已登记的旧名，等同 `base:cable_t0`，作为别名保留 | 隐含（grid-transmission.md） |
| `transformer_t1` | 1→0 变压器 | 1 | 连接第 1 级与第 0 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t2` | 2→1 变压器 | 2 | 连接第 2 级与第 1 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t3` | 3→2 变压器 | 3 | 连接第 3 级与第 2 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t4` | 4→3 变压器 | 4 | 连接第 4 级与第 3 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t5` | 5→4 变压器 | 5 | 连接第 5 级与第 4 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t6` | 6→5 变压器 | 6 | 连接第 6 级与第 5 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `transformer_t7` | 7→6 变压器 | 7 | 连接第 7 级与第 6 级两个段，高侧宽 1、低侧宽 4，容量按高侧额定功率，双向无损 | grid-transmission.md |
| `busbar_t4` | 一级母线 | 4 | 容量 3,000，不分能级，只能经端站接入 | long-range-transmission.md |
| `busbar_t6` | 二级母线 | 6 | 容量 30,000 | long-range-transmission.md |
| `busbar_t7` | 三级母线 | 7 | 容量 300,000 | long-range-transmission.md |
| `busbar_terminal_t1` | 1 级母线端站 | 1 | 一侧接能级 1 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t2` | 2 级母线端站 | 2 | 一侧接能级 2 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t3` | 3 级母线端站 | 3 | 一侧接能级 3 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t4` | 4 级母线端站 | 4 | 一侧接能级 4 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t5` | 5 级母线端站 | 5 | 一侧接能级 5 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t6` | 6 级母线端站 | 6 | 一侧接能级 6 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_terminal_t7` | 7 级母线端站 | 7 | 一侧接能级 7 的段（上限为额定功率 × 4），另一侧接母线，兼做变压 | long-range-transmission.md |
| `busbar_relay_t4` | 一级母线中继塔 | 4 | 每段最长 64 格，中继塔处可转向和分支 | long-range-transmission.md |
| `busbar_relay_t6` | 二级母线中继塔 | 6 | 同上，二级 | long-range-transmission.md |
| `busbar_relay_t7` | 三级母线中继塔 | 7 | 同上，三级 | long-range-transmission.md |
| `remote_station` | 远程输电站 | — | 成对使用，容量 10,000，每端固定自耗 200 单位/秒，双向 | long-range-transmission.md |
| `cable_support` | 线缆支架 | — | 把线缆架空固定的支撑方块，无电气作用 | 隐含（grid-transmission.md） |
| `cable_junction` | 线缆分线盒 | — | 一格内分支和并排多根同种线，容量按根数相加 | 隐含（grid-transmission.md） |
| `grid_switch` | 线路开关 | 0 | 手动或由控制信号断开、接通一段线路，用来临时切分电网段而不必拆线缆；不是过载保护 | 查漏（grid-transmission.md） |
| `grid_diode` | 单向阀 | 1 | 只允许能量沿一个方向通过，防止储能反向给发电侧或另一分区供电；容量按所连线缆 | 查漏（grid-transmission.md） |

## 8. 监控与仪表

读数来自同一个只读查询接口，不需要传感器套件。统计窗口（10 秒、1 分钟、10 分钟、1 小时）是界面功能，不是物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `readout_plate` | 读数牌 | 0 | 贴在设备或线缆上显示 1 个读数，随首台发电机解锁 | power-monitoring.md |
| `info_screen` | 信息屏 | 2 | 可拼接屏幕，从基地对象列表挑多个对象的多个读数 | power-monitoring.md |
| `threshold_switch` | 阈值开关 | 2 | 读数越过上下阈值时输出控制信号，带回差 | power-monitoring.md |
| `grid_meter` | 电网计量表 | 1 | 串在线路中，直接显示通过功率与窗口累计，读数牌的线缆专用形态 | 隐含（power-monitoring.md） |
| `alarm_lamp` | 报警灯 | 1 | 由控制信号驱动，显示等待原因或越限 | 隐含（power-monitoring.md） |
| `alarm_horn` | 报警蜂鸣器 | 1 | 由控制信号驱动的声音报警 | 隐含（power-monitoring.md） |
| `signal_cable` | 信号线 | 1 | 把阈值开关的信号送到被控设备；具体规则在逻辑与控制篇 | 隐含（power-monitoring.md） |

## 9. 燃料与耗材

热值按“每份或每 100 毫升”记。界面统一换算成“在当前发电机里能发多少单位”。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `firewood` | 木柴 | — | 固体燃料，热值 300/份 | fuel-generators.md |
| `charcoal` | 木炭 | — | 固体燃料，热值 800/份 | fuel-generators.md |
| `coal` | 煤 | — | 固体燃料，热值 1,000/份（矿方块沿用 `base:ore_coal`） | fuel-generators.md |
| `coke` | 焦炭 | — | 固体燃料，热值 1,600/份，焦炉另出焦油 | fuel-generators.md |
| `plant_oil` | 植物油 | — | 液体燃料，热值 200/100 毫升 | fuel-generators.md |
| `light_oil` | 轻油 | — | 液体燃料，热值 600/100 毫升 | fuel-generators.md |
| `refined_fuel` | 精制燃料 | — | 液体燃料，热值 1,800/100 毫升 | fuel-generators.md |
| `fuel_gas` | 可燃气 | — | 气体燃料，热值 300/100 毫升 | fuel-generators.md |
| `high_energy_fuel` | 高能燃料 | 4 | 液体燃料，热值 4,000/100 毫升，能级 4 化工产物 | fuel-generators.md |
| `sawdust` | 木屑 | — | 可燃废料，热值 50/份 | waste-to-power.md |
| `straw` | 秸秆 | — | 可燃废料，热值 80/份 | waste-to-power.md |
| `tar_residue` | 焦油渣 | — | 可燃废料，热值 300/份 | waste-to-power.md |
| `plastic_scrap` | 塑料边角 | — | 可燃废料，热值 600/份 | waste-to-power.md |
| `waste_solvent` | 废溶剂 | — | 可燃废料，热值 200/100 毫升 | waste-to-power.md |
| `ash` | 灰 | — | 焚烧产物，每 10 份固体废料 1 份，可用于肥料或建材 | waste-to-power.md |
| `enriched_fuel_t1` | 一号富集液 | 4 | 每毫升 600 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t2` | 二号富集液 | 4 | 每毫升 1,800 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t3` | 三号富集液 | 4 | 每毫升 5,400 单位 | enriched-fuel-reactor.md |
| `enriched_fuel_t4` | 四号富集液 | 4 | 每毫升 16,200 单位，需聚变产物 | enriched-fuel-reactor.md |
| `reactor_coolant` | 堆用冷却液 | — | 每输出 100 单位耗 1 毫升 | enriched-fuel-reactor.md |
| `reactor_booster` | 增益液 | — | 可选，多发 50% | enriched-fuel-reactor.md |
| `inert_waste_liquid` | 惰性废液 | — | 富集燃料堆产物，每毫升燃料产 1 毫升 | enriched-fuel-reactor.md |
| `fusion_feed_a` | 甲聚变料 | 5 | 聚变环原料，来自化工篇 | fusion.md |
| `fusion_feed_b` | 乙聚变料 | 5 | 聚变环原料，来自化工篇 | fusion.md |
| `hot_plasma` | 高温等离子 | 5 | 聚变环产物，等离子涡轮每毫升 800 单位 | fusion.md |
| `cooled_plasma` | 冷却等离子 | 5 | 涡轮排出，可再加热或作工艺热源 | fusion.md |
| `fission_rod_fresh` | 新燃料棒 | 3 | 裂变燃料棒的物品形态，满功率可用 7,200 秒 | 隐含（fission-core.md） |
| `fission_rod_spent` | 乏燃料棒 | 3 | 耗尽后留在格子里，交化工篇再处理 | fission-core.md |
| `decay_pellet` | 衰变芯块 | 3 | 衰变热电池的燃料，带初始强度和半衰期，规则沿用放射源；来自化工篇产物 | 查漏（fission-core.md、industry-core/culture-and-radiation.md） |
| `decay_pellet_spent` | 失效芯块 | 3 | 强度降到阈值以下的芯块，不再发电，回收后交化工篇再处理 | 查漏（industry-core/culture-and-radiation.md） |
| `brick` | 砖 | — | 小锅炉和锅炉配方用 | steam-boilers.md |
| `firebrick` | 耐火砖 | — | 焚烧炉和大型内衬配方用 | waste-to-power.md |
| `coolant_loop_fluid` | 工艺冷却液 | — | 聚变和反应堆部件的冷却套用液，化工篇确定 | 隐含（fusion.md） |

## 10. 组件

组件的完整定义在材料与组件篇，这里按档位登记电力配方用到的全部档位。档位 0 至 7 各一种，id 规则 `base:{组件}_t{档位}`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `machine_hull_t0` | 0 级机壳 | 0 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t1` | 1 级机壳 | 1 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t2` | 2 级机壳 | 2 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t3` | 3 级机壳 | 3 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t4` | 4 级机壳 | 4 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t5` | 5 级机壳 | 5 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t6` | 6 级机壳 | 6 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `machine_hull_t7` | 7 级机壳 | 7 | 设备外壳，决定设备能级（供电等级上限） | industry-core/materials.md |
| `drive_unit_t0` | 0 级驱动件 | 0 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t1` | 1 级驱动件 | 1 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t2` | 2 级驱动件 | 2 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t3` | 3 级驱动件 | 3 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t4` | 4 级驱动件 | 4 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t5` | 5 级驱动件 | 5 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t6` | 6 级驱动件 | 6 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `drive_unit_t7` | 7 级驱动件 | 7 | 旋转动力，高一级时解锁超频档 | industry-core/materials.md |
| `fluid_unit_t0` | 0 级流体件 | 0 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t1` | 1 级流体件 | 1 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t2` | 2 级流体件 | 2 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t3` | 3 级流体件 | 3 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t4` | 4 级流体件 | 4 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t5` | 5 级流体件 | 5 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t6` | 6 级流体件 | 6 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `fluid_unit_t7` | 7 级流体件 | 7 | 泵送，决定流体口吞吐，发电机和泵用 | industry-core/materials.md |
| `control_board_t0` | 0 级控制板 | 0 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t1` | 1 级控制板 | 1 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t2` | 2 级控制板 | 2 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t3` | 3 级控制板 | 3 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t4` | 4 级控制板 | 4 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t5` | 5 级控制板 | 5 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t6` | 6 级控制板 | 6 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `control_board_t7` | 7 级控制板 | 7 | 决定并行工位，光伏高级板合成用 | industry-core/materials.md |
| `insulation_layer` | 绝缘层 | 1 | 一级粗铜线的包覆 | grid-transmission.md |
| `cooling_jacket` | 冷却套 | 5 | 超导线的低温外套 | grid-transmission.md |
| `superconductor_core` | 超导线芯 | 5 | 超导线内芯 | grid-transmission.md |
| `superconductor_coil_t5` | 5 级超导线圈 | 5 | 约束磁体的核心部件，由超导线和冷却套绕制，磁体配方用 | 查漏（fusion.md） |
| `superconductor_coil_t6` | 6 级超导线圈 | 6 | 约束磁体的核心部件，由超导线和冷却套绕制，磁体配方用 | 查漏（fusion.md） |
| `superconductor_coil_t7` | 7 级超导线圈 | 7 | 约束磁体的核心部件，由超导线和冷却套绕制，磁体配方用 | 查漏（fusion.md） |

## 11. 材料与形态（电力专用）

**材料以 `../industry-core/materials.md` 及其内容清单（`../industry-core/content.md`，合并后）为准。** 铁、铜、铝、钢、钛合金、难熔合金和聚合物是通用工业材料，形态、加工路线和 id 都归工业核心类，本文件不再重复登记，只在配方里引用（`iron_*`、`copper_*`、`aluminum_*`、`steel_*`、`titanium_alloy_*`、`refractory_alloy_*`、`polymer_*`）。前一版登记的这七组共 59 个 id 已从本清单删除，见文末“待补与其他类的交界”。

本文件只保留电力专用的三种材料，id 规则 `base:{材料}_{形态}`，形态后缀固定：`dust` 粉、`fines` 碎粉、`ingot` 锭、`plate` 板、`rod` 杆、`wire` 线、`gear` 齿轮、`tube` 管、`molten` 熔融。晶体类用 `block` 晶块、`slice` 切片。形态由类别推导：金属 9 种，晶体 5 种（粉、碎粉、晶块、切片、杆）。若工业核心类的清单后来收录同名材料，以那边为准，这里删除。

| 材料 id 前缀 | 名称 | 类别 | 加工档 | 形态数 | 主要电力用途 |
| --- | --- | --- | ---: | ---: | --- |
| `conductor_alloy_*` | 高导合金 | 金属 | 3 | 9 | 合金线、高压合金线 |
| `superconductor_*` | 超导合金 | 金属 | 5 | 9 | 超导线、超导线圈、约束磁体 |
| `solar_crystal_*` | 光伏晶体 | 晶体 | 1 | 5 | 光伏板的晶体切片 |

共 23 个 id：`conductor_alloy_{dust,fines,ingot,plate,rod,wire,gear,tube,molten}`、`superconductor_{dust,fines,ingot,plate,rod,wire,gear,tube,molten}`、`solar_crystal_{dust,fines,block,slice,rod}`。加工档和用途是本类的需求，材料表的属性以材料篇为准。

## 12. 工具

电力类自己的手持工具。通用采集工具归工具类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `grid_scanner` | 电网扫描仪 | 1 | 手持，显示线缆已用/容量、电网段能级和瓶颈位置，对应扫描视图 | grid-transmission.md |
| `cable_cutter` | 线缆钳 | 0 | 拆线、切分电网段 | 隐含（grid-transmission.md） |
| `wrench` | 扳手 | 0 | 旋转设备朝向，调整能量口方向与配置 | 隐含（grid-transmission.md） |
| `rod_tongs` | 燃料棒夹钳 | 3 | 取放燃料棒和乏燃料棒 | 隐含（fission-core.md） |
| `rotor_puller` | 叶轮拆装器 | 2 | 更换叶轮和叶片 | 隐含（large-turbines.md） |
| `descaling_brush` | 除垢刷 | 0 | 刮除锅炉内壁水垢，恢复日照锅炉产汽 | 查漏（steam-boilers.md） |
| `gauge_probe` | 读数探针 | 1 | 手持查询任一设备的读数和等待原因，不需要放读数牌 | 隐含（power-monitoring.md） |

## 13. 装饰与功能方块

纯装饰方块不参与电网。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `control_console` | 控制台 | — | 装饰，一面墙的仪表台 | 隐含（power-monitoring.md） |
| `chimney` | 烟囱 | — | 装饰，锅炉与焚烧炉排烟 | 隐含（steam-boilers.md） |
| `cooling_tower` | 冷却塔块 | — | 装饰，反应堆与聚变环旁 | 隐含（enriched-fuel-reactor.md） |
| `insulator` | 绝缘子 | — | 装饰，架空线缆与母线的支点 | 隐含（long-range-transmission.md） |
| `warning_sign` | 警示牌 | — | 装饰，标识高能区域 | 隐含（power-monitoring.md） |
| `grid_label` | 电网标牌 | — | 手写标签，标记电网段名称，读数牌可显示 | 隐含（power-monitoring.md） |
| `solar_mount` | 光伏支架 | — | 装饰与支撑，保证板上方无遮挡 | 隐含（solar.md） |
| `indicator_lamp` | 指示灯 | 1 | 功能方块，有电发光，可作为简单的电网状态指示 | 隐含（power-monitoring.md） |
| `spent_rod_cask` | 乏燃料储运桶 | 3 | 功能方块，容纳乏燃料棒和失效芯块，防止放射影响周边，可被物流接口取放 | 查漏（fission-core.md、industry-core/culture-and-radiation.md） |

## 14. 玩法循环

每条循环一行：循环名｜起点｜步骤涉及的 id｜产出/反馈｜解锁档位。id 省略 `base:` 前缀；`x_t0~t7` 表示 `x_t0` 到 `x_t7` 全部，`x_t1~t7_w1/w2/w4` 表示各能级各宽度的全部组合，`m_*` 表示该材料的全部形态。通用材料和组件（`iron_*`、`steel_*`、`polymer_*`、`machine_hull_t0~t7`、`drive_unit_t0~t7`、`fluid_unit_t0~t7`、`control_board_t0~t7` 等）的获取与回收见工业核心类，这里只写它们在电力配方里的位置。本节每个 id 至少出现在一条循环里，不进任何循环的只有标注“纯装饰”的方块。

### 14.1 起步与热能电力

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 冷启动 | 没有任何电源，造不出第一台设备 | `hand_crank_t0` → `cable_t0` / `cable` → `readout_plate`；设备外壳用 `machine_hull_t0` | 玩家手转发电，读数牌显示功率；撑到第一台蒸汽机上线后停用手摇 | 0 |
| 蒸汽起步 | 手摇撑不住连续负载 | `water_pump_t0` 取水 → `water` → `boiler_small_t0`（`brick`、`firewood` / `charcoal` / `coal`）→ `steam` → `steam_tank_t0` → `steam_engine_t0` → `cable_t0`；烟囱 `chimney` 排烟 | 100 秒升温后稳定 10 单位/秒；读数牌提示缺水或缺燃料；冷启动循环退役 | 0 |
| 砖炉扩容 | 小锅炉效率 50% 不够用 | `brick` → `boiler_brick_controller_t2` + `boiler_firebox_t2`（2 至 9 块）+ `boiler_water_tank_t2`（与火箱等数）+ `structure_shell_t2` → `steam_tank_t0` | 效率升到 75%，同样燃料多一半蒸汽；界面显示火箱热度与满罐少烧量 | 2 |
| 汽轮机闭环 | 蒸汽需求升到能级 3 | `turbine_controller_t3` + `turbine_steam_inlet_t3` + `steam_valve_t3` + `turbine_rotor_mount_t3` + `turbine_condensate_outlet_t3`；冷凝水接回 `water` → 锅炉 | 蒸汽 → 电 → 冷凝水 → 锅炉的完整闭环；进汽阀设定负载，水仓满时少进汽，不浪费 | 3 |
| 叶轮磨损与更换 | 叶轮寿命进入最后 1 小时提示 | `turbine_rotor_iron` → `turbine_rotor_steel` → `turbine_rotor_titanium` → `turbine_rotor_refractory`（逐级升级）；`rotor_puller` 手动更换；`rotor_feeder_t3` 自动更换；旧叶轮按材料回收（工业核心类） | 磨损只让效率减半不停机；更换同一时刻生效；升级叶轮直接提高峰值效率与最佳流量 | 2–5 |
| 液体与气体燃料发电 | 有了化工产物，想要不靠蒸汽的电源 | `generator`（首台）→ `generator_t2`；气体版 `gas_generator_t1` → `gas_generator_t2`；燃料 `plant_oil` / `light_oil` / `refined_fuel` / `fuel_gas`；固体来源 `coke`、`tar_residue` | 热值统一换算成“能发多少单位”；按需出力，负载不足少烧；燃料不足时优先级表提示缺口 | 1–2 |
| 大型燃烧室 | 单方块上限 30 / 90 不够 | `combustion_chamber_controller_t3` + `combustion_chamber_liner_t3` + `structure_shell_t3` + `energy_port_t3_w1` 起；`high_energy_fuel` 作高档燃料 | 每个发电口 270，效率 80%；换燃料即可对比效率 | 3–4 |
| 废料焚烧与灰回收 | 工厂副产物堆积 | `sawdust` / `straw` / `tar_residue` / `plastic_scrap` / `waste_solvent` → `incinerator_t1`（`brick`、`firebrick`）→ 电 + `ash`；`ash` 经物流送出作肥料或建材；扩容用 `incinerator_large_controller_t3` + `incinerator_large_liner_t3` | 清掉副产物同时发电；灰仓满时停烧，界面提示“灰仓满”；灰的再利用闭环 | 1，大型 3 |
| 焦炭与煤的燃料链 | 想把煤变成更好的燃料 | `ore_coal`（已登记 `base:ore_coal`）→ `coal` → `coke`（焦油另出为 `tar_residue`）→ 发电或焚烧 | 同样的煤，经焦炉后热值 1,000 升到 1,600，副产焦油也能发电 | 1 |

### 14.2 可再生与零燃料

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 光伏扩建 | 晶体切片解锁 | `solar_crystal_*`（`solar_crystal_block` → `solar_crystal_slice`）→ `solar_panel_t1` → 4 块合成 `solar_panel_t2`（`control_board_t2`）→ 4 块合成 `solar_panel_t3`（`control_board_t3`）；`solar_mount` 保证上方无遮挡 | 白天免费电、夜间为 0；高档板按 4 倍升级；摆放预览高亮遮挡 | 1–3 |
| 昼夜平滑 | 夜间停电 | 光伏板 + `battery` / `battery_t2` / `battery_t3` + `charge_priority_controller` | 白天富余充入储能，夜间放出；出力优先级让免费电源先用 | 1–3 |
| 风场选址 | 木叶片风机解锁 | `wind_hub` + `blade_wood` → `blade_metal` → `blade_composite`；`wind_tower_segment` 抬高；`gauge_probe` 查看遮挡项；`rotor_puller` 换叶片 | 高度、遮挡、天气三项都在界面显示；强风自动顺桨不损坏；选址即玩法 | 0–2 |
| 水轮取流水 | 溪流旁有流水格 | `waterwheel_t0` → `waterwheel_t1`；`gauge_probe` 看计入的水格 | 每格流水固定出力，界面标出计入的水格；零燃料能级 0 电源 | 0–1 |
| 地热探索 | 找到热源区 | `geothermal_vent`（世界生成，不可合成）→ `geothermal_well_t1`（每处最多 4 口） | 固定输出 30，不耗材料；第 5 口提示“热源已满”；探索奖励 | 1 |
| 日照锅炉与除垢 | 白天需要蒸汽，不想烧燃料 | `water_pump_t0` → `water` → `solar_boiler_t0` → `steam` → 蒸汽机或汽轮机；水垢积累后用 `descaling_brush` 刮除 | 夜里不产汽；产汽随水垢缓降，界面提示除垢时机；一个定期维护的小循环 | 0 |
| 衰变热电池据点 | 偏远据点无法补给燃料 | `decay_pellet` → `decay_generator_t1` → `decay_pellet_spent` → `spent_rod_cask` → 化工再处理 | 输出按半衰期阶梯下降，界面给出降到阈值的时刻；到期更换芯块，失效芯块安全存放 | 1 |

### 14.3 核能与聚变

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 裂变堆芯布局 | 能级 3 材料就绪 | `fission_core_controller_t3` + `fission_core_casing_t3` + `fission_fuel_rod` + `fission_heat_sink` → 加入 `fission_moderator` 调布局；`rod_tongs` 手工放取，`fission_rod_port` 物流存取 | 界面预览每格发电发热；超过 50% 降功率、80% 停堆，不爆炸；先散热片后慢化块的优化阶梯 | 3 |
| 燃料棒更换与乏燃料 | 棒寿命 7,200 秒将尽 | `fission_rod_fresh` → 运行 → `fission_rod_spent` → `spent_rod_cask` → 化工篇再处理 → 新燃料 | 乏燃料留在格里直到取出；储运桶避免放射影响；再处理产物回到燃料链 | 3 |
| 富集燃料堆 | 能级 4 与化工产物 | `enriched_reactor_controller_t4` + `enriched_reactor_casing_t4` + `reactor_coolant_port_t4`（`reactor_coolant`）；燃料 `enriched_fuel_t1` → `enriched_fuel_t2` → `enriched_fuel_t3` → `enriched_fuel_t4`；可选 `reactor_booster_port_t4`（`reactor_booster`）；`reactor_waste_port_t4` 排 `inert_waste_liquid`；`cooling_tower` 装饰 | 按需燃烧；冷却液、废液仓满时受限并提示；增益液多发 50%；四号液需聚变产物，形成升级阶梯 | 4 |
| 聚变首次启动 | 能级 5 材料齐，储能阵列就绪 | `fusion_ring_controller_t5` + `fusion_ring_segment_t5` + `fusion_magnet_t5`（`superconductor_coil_t5`、`superconductor_*`）+ `fusion_fuel_port_t5`（`fusion_feed_a`、`fusion_feed_b`）+ `fusion_plasma_port_t5`；`coolant_loop_fluid` 与 `cooling_jacket` 冷却 | 先从储能阵列注入启动能量，缓冲满后点火；断电只暂停不清零；界面显示启动进度与缓冲 | 5 |
| 等离子发电与回流 | 环已点火 | `hot_plasma` → `plasma_turbine_controller_t5` + `plasma_turbine_casing_t5` → 电 + `cooled_plasma` → 再加热或工艺热源 | 每毫升等离子 800 单位；冷却等离子回收，形成热回路 | 5 |
| 聚变代际升级 | 一代环稳定运行 | `fusion_ring_controller_t6` / `t7` + `fusion_ring_segment_t6` / `t7` + `fusion_magnet_t6` / `t7`（`superconductor_coil_t6` / `t7`）；`fusion_fuel_port_t5`、`fusion_plasma_port_t5` 端口通用 5–7；`warning_sign` 标识 | 启动能量按代提升 10 倍，维持功率随之上升；二、三代作终局供电 | 6–7 |

### 14.4 储能与电网

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 单方块储能阶梯 | 需要削峰填谷 | `battery_pack_t1` → `battery`；`battery_pack_t2` → `battery_t2`；`capacitor_pack_t3` → `battery_t3` | 容量 5 万、40 万、300 万；富余免费电先充，不足时放；储能柜能量口宽度随档升 | 1–3 |
| 手持电池 | 离基地使用电动工具 | `cell_t1` → `cell_t2` → `cell_t3`；`battery_charge_slot` 在柜内充电 | 从柜内存量充电，不占能量口；出门带满电池，回来补充 | 1–3 |
| 阵列扩容 | 单方块柜装不下 | `storage_array_controller` + `structure_shell_t3` / `t5` / `t7` + `array_cell_t3` → `array_cell_t5` → `array_cell_t7` | 所有单元共用一个能量池；外壳等级限制可装单元；结构失效只暂停，存量保留 | 3–7 |
| 抽水蓄能 | 有水位差，想要低成本大容量 | `dam_wall_block` 围上水库 + `reservoir_intake` 标下水源 + `reservoir_gauge` 看高差 + `pumped_station_controller_t2` + `pump_unit_t2` / `turbine_unit_t2`；升级 `pump_unit_large_t4` / `turbine_unit_large_t4` | 往返效率 72% 可见；水位计显示储能与最大储能；结构失效暂停，水量保留 | 2、4 |
| 线缆升级 | 线缆容量成为瓶颈 | `cable_t0` → `cable_t1`（`copper_*`、`insulation_layer`）→ `cable_t2`（`aluminum_*`、`polymer_*`）→ `cable_t3`（`conductor_alloy_wire`）→ `cable_t4` → `cable_t5`（`superconductor_core`、`cooling_jacket`）→ `cable_t6` → `cable_t7`；`cable_junction` 并排分线；`cable_support` + `insulator` 架空 | 扫描视图高亮瓶颈段；并排 2 或 4 根是放置方式，不是新物品；升级后负载自动恢复 | 0–7 |
| 变压分段 | 低压设备要接高压电源 | `transformer_t1~t7` 连接相邻两级；`energy_port_t1~t7_w1/w2/w4` 选宽度；`structure_shell_t0~t7` 选外壳等级 | 过压或等级不符只隔离该面，不烧线；订单面板说明是“供电等级不足”还是“可用功率不足” | 1–7 |
| 线路开关与单向阀 | 想切分分区或防止反向供电 | `grid_switch` 切段 → `grid_diode` 防反向 → `grid_label` 命名分区 | 不拆线缆就能隔离检修；储能不会倒灌到发电侧 | 0–1 |
| 母线与远程输电 | 电站和工厂分开建 | `busbar_terminal_t1~t7` → `busbar_t4` → `busbar_relay_t4`；升级 `busbar_t6` / `busbar_t7` 与对应 `busbar_relay_t6` / `t7`；短距用成对 `remote_station` | 一级母线能级 4 解锁，每段最长 64 格，中继塔转向分支；远程站每端自耗 200，列账显示 | 1–7 |

### 14.5 监控、报警与自动化阶梯

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 读数与排障 | 设备暂停却不知原因 | `readout_plate`（随首台发电机）→ `gauge_probe` 手持查询 → `grid_scanner` 看线缆占用 → `grid_meter` 串在线路中 → `wrench` 调口 → `cable_cutter` 切段 | 界面直接给出“缺燃料 / 缺水 / 供电等级不足 / 线缆满载”等等待原因；处理后立即继续 | 0–1 |
| 多对象监控 | 基地设备增多 | `info_screen` 选多个对象多个读数，`control_console` 排布 | 10 秒、1 分钟、10 分钟、1 小时窗口统计；一面墙看全局 | 2 |
| 阈值报警 | 想在断电前得到提醒 | `threshold_switch`（带回差）→ `signal_cable` → `alarm_lamp` / `alarm_horn` / `indicator_lamp`；`warning_sign` 标注高能区 | 储能低于阈值亮灯鸣响，回差避免抖动 | 1–2 |
| 无人值守阶梯 | 玩家想离开基地 | 手动换燃料 → 物流喂料（`rotor_feeder_t3`、`fission_rod_port`）→ `charge_priority_controller` 设优先级 → `threshold_switch` 联动启停备用发电机 | 每升一阶，要玩家介入的事就少一件；最后只剩更换到期的叶轮与芯块 | 1–5 |
| 供电不足暂停恢复 | 负载超出线缆容量 | 订单提示 → `grid_scanner` 找瓶颈 → 升级 `cable_t*` 或加并排 → `transformer_t*` / `energy_port_t*` 拓宽 → 暂停设备同一时刻继续 | 不丢进度、不损毁；提示说明具体缺口 | 0–7 |

### 14.6 材料与装饰

| 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 电力专用材料链 | 需要线材与晶体 | `conductor_alloy_*`：粉 → 锭 → 杆 → 线 → `cable_t3`；`superconductor_*`：锭 → 线 → `superconductor_core` → `cable_t5` / `superconductor_coil_t5~t7`；`solar_crystal_*`：晶块 → 切片 → 光伏板；碎粉按工业核心类的损耗规则返还 | 每个加工档的材料，配方树能追溯到当前可做的第一步；回收再利用，无损耗的机器路线省碎粉 | 1–5 |
| 厂房装饰 | 想让电站像电站 | `chimney`（锅炉、焚烧炉旁）、`cooling_tower`（反应堆、聚变环旁）、`insulator`（架空线）、`solar_mount`、`control_console`、`warning_sign` | 纯装饰，不参与电网；`insulator`、`solar_mount` 兼有支点作用 | — |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 发电机（单方块） | 17 |
| 锅炉与蒸汽 | 7 |
| 大型结构：控制器与专用部件 | 46 |
| 通用外壳与能量口 | 29 |
| 叶轮与叶片 | 8 |
| 储能 | 11 |
| 变压、线缆与长距离输电 | 34 |
| 监控与仪表 | 7 |
| 燃料与耗材 | 33 |
| 组件 | 38 |
| 材料与形态（电力专用，展开） | 23 |
| 工具 | 7 |
| 装饰与功能方块 | 9 |
| **合计** | **269** |

较上一版（314）：补入 14 个，删除与工业核心类重复的通用材料 59 个。玩法循环 37 条（第 14 节），有意不做 19 条。

第二轮覆盖核对补入的 42 个条目、17 条循环和 17 条有意不做见 `content-coverage.md`，不并入上表。

## 待补与其他类的交界

- **材料与组件**：材料以工业核心类（`../industry-core/materials.md` 及其内容清单）为准。本类只保留电力专用的三种材料（高导合金、超导合金、光伏晶体）；通用材料七组（铁、铜、铝、钢、钛合金、难熔合金、聚合物）共 59 个 id 已删除，改用交叉引用。组件档位表（第 10 节）仍保留，工业核心类若登记同名 id，以那边为准，这里删除。
- **大型结构通用部件**：结构外壳、能量口按本类登记，控制器的通用规则和失效暂停归大型结构篇。若结构类另有外壳 id，需合并。
- **化工与流体**：蒸汽、冷却液、增益液、聚变料、等离子和各种燃料流体在这里按电力需求登记。分馏、精制、聚变料配方和流体管道 `base:fluid_pipe_t0` 到 `_t7`、储罐 `base:tank` 归化工和物流类。蒸汽罐 `steam_tank_t0` 是否独立于通用储罐，待确认。
- **逻辑与控制**：阈值开关的信号线和接收规则归逻辑与控制篇，这里只登记方块。
- **终局**：分层储能塔归 `../endgame/energy-vault.md`，不在本清单内。
- **世界生成**：地热热源区是世界方块，分布归区域与地形篇。
- **线缆容量待定**：能级 0、4、6、7 的线缆容量设计没有写，需要补。
- **叶轮寿命与叶片磨损**：叶轮、叶片是否有物品耐久条，以及更换工具，待确认。
- **隐含条目**：来源标“隐含”的条目共 46 个，来源标“查漏”的条目共 14 个，都需要维护者逐项确认是否保留。
- **可选扩展**：线损、电流和过载损毁不在基础规则内，若后来加回，需要新增保险丝、断路器等条目。
- **查漏补入的玩法**：手摇发电机、日照锅炉与除垢、衰变热电池、取水机、叶轮自动供给口、线路开关与单向阀、乏燃料储运桶，都是为补全循环而加，数值多数待定，需要拍板是否纳入首批。
- **取水来源**：锅炉的第一桶水从哪来，目前只有取水机（本类）与魔法类的恒流水罐两种思路，需要和物流类、魔法类确认不重复。
- **单向阀是否算“过载保护”**：本清单的单向阀只控制方向，不限流；若维护者认为它越过了“无保险丝”的基础规则，可以删除。


## 有意不做

下面是参考内容里存在、但我们判断不需要的类别，以及理由。设计里已明确不要的条目（压缩版发电机、线损、过载损毁等）也一并列出，方便以后回看。

1. **电压与电流分离、线损、过载烧线、过压爆炸。** 决策 0004 已定：只看能级，过压只隔离该面。保留会让新手一次接错线就毁掉产线。
2. **超高档单方块发电机阶梯。** 单方块发电机停在能级 2，之后全部走大型结构，避免同一能级有一长串只差数字的机型。
3. **多种燃料棒材质与逐档燃料棒。** 裂变只做一种燃料棒，升级靠布局和慢化，高档燃料由富集堆承担。
4. **魔法能量转换与吸收类发电机。** 归魔法类，那边自行决定与电网的接口。
5. **全局无线能量网络与跨维度输电。** 远程输电站加母线已覆盖远距离需求；无限量全局网络会让选址、容量和输电档位失去意义。
6. **点对点微波或激光输电。** 同上，且需要额外的瞄准与损耗模型。
7. **温差发电。** 需要热场建模（热源与冷源的温度差），本体没有这个模型，地热井和锅炉已覆盖热能利用。
8. **熔岩锅炉与熔岩发电。** 熔岩搬运与地热“选址即奖励”的定位冲突，且运输容易出事故。
9. **避雷与雷暴发电。** 天气只有风力项，没有雷暴设计，不为一种发电新增天气系统。
10. **压缩版与多合一发电机。** kinetic-renewables.md 已明确不做；光伏的 4 合 1 升级是同一设备升档，不是压缩。
11. **聚光塔与反射镜阵。** 日照锅炉加光伏已覆盖“用阳光”的两种玩法，聚光阵增加大量放置与瞄准而收益不大。
12. **多槽充电仓与充放电总线。** 储能柜内的充电槽加物流接口已足够，不再单列一类机器。
13. **机械传动与应力网络。** 本体只有一种能量，水轮和风机直接发电，不引入第二套动力网络。
14. **空气进气口与大气资源。** 本体没有空气作为资源，燃气发电机只吃气体燃料。
15. **污染系统。** 本体没有污染玩法，焚烧只产灰；加污染需要世界规则配合，不在电力类范围。
16. **堆芯爆炸与干烧爆炸。** 裂变堆自动降功率，锅炉缺水不爆炸，已在各篇写明。
17. **用能量合成特殊物品的注入台。** 配方耗能由超频档和束能窗口覆盖，不另做一类机器。
18. **红石类信号输出模块。** 阈值开关加信号线已覆盖，信号规则归逻辑与控制篇。
19. **装备与载具内置能量系统。** 手持电池由本类提供，装备供能由工具类决定。

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
