# 工业核心：玩法循环

**状态**　提案，待维护者确认。关联任务 #158、#205。本篇是 [content.md](content.md) 的分册，含第 14 节「玩法循环」，条目表见 [content.md](content.md)、[content-materials.md](content-materials.md) 与 [content-supplement.md](content-supplement.md)。循环表省略 `base:` 前缀。

## 14 玩法循环

本节列出工业核心类的全部玩法循环。循环表省略 `base:` 前缀，id 中的 `<…>` 表示按材料或档位展开，`_tN` 表示该族按档位逐级替换。「解锁档位」指循环可完整运转所需的供电等级，与决策 0004 的首件、稳定生产、规模供应三段对应。本类不设随机故障，「故障与维护」一律写成耗材循环：缺耗材时不开新批，订单写明原因，补上即接续。

### 14.1 获取与加工

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 首件金属线 | 看见露头，手挖矿体 | outcrop_<矿石>、prospector_t1、ore_<矿石>、workbench、furnace、slag、ingot_<材料>、hammer、file、plate_<材料>、rod_<材料> | 第一块锭，再手工锤成板、锉成杆；炉渣单列损耗，碎粉留在背包 | t0–t1 |
| 碎粉回收小循环 | 背包里的碎粉 | fines_<材料>、powder_<材料>、crusher、furnace、ingot_<材料> | 4 份碎粉合成 1 份粉，粉入炉再变锭，手工损耗全数收回 | t0–t1 |
| 手工混粉合金 | 两种金属粉 | workbench、powder_copper、powder_tin、powder_bronze、furnace、alloyer_t1 | 先在工作台按比例混粉烧成青铜，再造合金炉改为批量，合金微份守恒 | t0–t2 |
| 直接熔炼到选矿升级 | 一批矿石 | ore_<矿石>、furnace_t2、crusher、washer_t1、fines_<材料>、tailings、separator_t3、port_item_out | 直接熔炼 1 锭，洗选后 1.5 倍，尾砂补收后 2 倍；仓满时尾砂不开新批并报缺空间 | t1–t3 |
| 尾砂后补收 | 库存里的尾砂 | tailings、separator_t3、ore_complex_controller_t2、fines_<材料>、warehouse | 造出三级分离机后一次清空旧库存，早期矿石回头增值 | t3–t6 |
| 矿根永续供料 | 三级探测器看到矿根 | prospector_t1、ore_root_0…4、drill_t1、pipe_t0…t7、chest | 钻机按固定序列出矿，存档前后序列一致，矿床不再需要搬家 | t1–t3 |
| 形态加工阶梯 | 锭 | press、lathe_t1、wire_drawer_t1、former_t1、plate_<材料>、rod_<材料>、wire_<材料>、gear_<材料>、tube_<材料>、assembler | 手工有损变机器无损，每步产物的微份核对一致，配方树并排对比手工与机器 | t1–t5 |
| 并行换模 | 订单队列里出现不同工艺 | forming_controller_t2、ore_complex_controller_t2、blueprint_<结构>、shell_t1 | 一座结构换模 5 秒覆盖多工艺，预览列出换模次数与累计等待 | t2–t6 |
| 熔融与铸造 | 一批锭或旧件 | melter_t2、molten_<材料>、caster_t2、foundry_controller_t3、tank、fluid_pipe_t0…t7 | 熔融态可存可管输，铸成需要的形态，没有损耗，用来重铸与调配形态 | t2–t6 |
| 合金配比 | 两种基础金属 | alloyer_t1、foundry_controller_t3、ingot_bronze、ingot_brass、ingot_steel、ingot_stainless、solder、powder_carbon | 青铜、黄铜、钢、不锈钢、焊料按声明比例产出，缺哪种原料订单直接说明 | t1–t4 |
| 回收与再利用 | 过期的中间件、旧一代控制板、多余成品 | recycler_t2、powder_<材料>、fines_<材料>、molten_<材料>、source_rod_depleted、warehouse | 拆回粉与碎粉，损耗声明单列，粉再回炉，库存里不再有永远用不上的零件 | t2–t5 |
| 玻璃与晶体 | 石英矿石 | ore_quartz、powder_quartz、furnace_t2、boule_glass、slice_glass、boule_silicon、slice_silicon、shell_window | 石英熔成玻璃，再切成片做观察窗与壁板；硅走洁净车间线 | t1–t3 |

### 14.2 热工与高温冶炼

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 开炉预热与连续生产 | 冷炉与一张长单 | smelter_controller_t1、smelter_chamber、port_energy_t1、liner_t1、cable_t0…t7 | 订单预览并排给出低温先交付与高温先交付，连续生产摊薄预热 | t1–t4 |
| 炉衬升级阶梯 | 一级炉衬 | liner_t1、ore_chromium、ingot_chromium、ingot_tungsten、refractory_brick | 炉温上限 2,000、3,000、4,500 度，解锁新配方，旧配方更快更省 | t1–t4 |
| 耐火砖供给（维护循环） | 耗材口里的砖耗尽 | ore_clay、clay、powder_clay、powder_quartz、furnace、refractory_brick、port_supply、warehouse、sensor_stock | 黏土烧成砖，库存传感器在砖不足时亮灯；每 20 批扣 1 块，缺砖停开新批但不丢进度 | t1–t4 |
| 热锭冷却 | 高温配方产出热锭 | hot_ingot、cooling_rack、cooler_t2、coolant、warm_water、ingot_<材料> | 首件靠冷却架慢冷，后期冷却器 5 秒一块，冷却后锭进入普通仓库 | t0–t4 |
| 冷却液闭环 | 水 | water_pump_t1、water、chem_controller_t2、coolant、cooler_t2、warm_water、tank、fluid_pipe_t0…t7 | 冷却液耗用后变温水，再回化工结构降温，水量守恒可核对 | t2–t4 |
| 烟尘闭环 | 冶炼产生烟尘 | soot、port_exhaust、scrubber、powder_carbon、ore_coal、ingot_steel | 排放口满则停批；净化器自动把烟尘变回碳粉，给合金配方使用 | t1–t4 |

### 14.3 结构建造与自动化

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 蓝图建造与失效修复 | 空白蓝图 | blueprint_blank、blueprint_<结构>、shell_t1、shell_window、port_item_in、port_item_out、port_fluid_in_t1、port_fluid_out_t1、port_energy_t1、port_supply、port_exhaust | 投影预览，事件触发检查，缺格列表高亮，失效保留进度，修好接续 | t1–t7 |
| 订单预览与卡点排查 | 一张新订单 | order_terminal_t1、warehouse、chest、blueprint_<结构> | 下单前看首批与整单交期、峰值功率和能耗；开工后看到每个卡点的原因 | t1 起 |
| 自动化阶梯 | 手动操作一台机器 | signal_switch、wire、port_signal、sensor_stock、status_lamp、regulator、order_terminal_t1 | 手动开关，再靠传感器自动补料，再靠状态灯远看巡视，最后无人值守 | t1–t5 |
| 能量与线缆约束 | 新设备接入电网 | cable_t0…t7、cable、port_energy_t1、generator、battery、casing_t1 | 线缆档位只是约束，更换线缆不升等级；过压与欠压在输入面单独报告 | t0–t7 |
| 物料与流体管线 | 一条产线 | pipe_t0…t7、pipe、fluid_pipe_t0…t7、fluid_pipe、port_item_in、port_item_out、bucket | 桶只做首件和应急，量产走管道，吞吐与耐温随档位 | t0–t7 |
| 车间布置与外观 | 一座完成的车间 | pipe_rack、floor_grate、hazard_plate、stripe_floor、catwalk、industrial_lamp、tier_plaque | 纯装饰与标识，只影响观感与辨识，不参与任何配方与判定 | t0 起 |

### 14.4 组件升级与电路

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 降额到满额到超频 | 首台设备降额装配 | casing_t1、control_board_t1、drive_t1、actuator_t1、fluid_part_t1、assembler | 低一级组件仍可装配但只有 1 个工位，换板恢复满额，换驱动件解锁超频，界面指出哪个组件拖后腿 | t1–t7 |
| 控制板分代 | 上一代控制板 | discrete_part、substrate、solder、control_board_t1、chip_g2…g5、assembler | 用上一代做出下一级板，换新工艺后同能级配方更省，旧库存照用 | t1–t7 |
| 洁净车间良率 | 一级洁净车间 | plant_terminal_wafer、cleanroom_panel、cleanroom_door、plant_filter_t1、wafer_saw_t3、wafer_stepper_t3、boule_silicon、slice_silicon、wafer_g2…g5、chip_g2…g5、acid、fines_silicon | 洁净度升降与开门降 70，开工锁定良率；少出的部分以碎晶返还，粉碎后重新拉晶 | t3–t6 |
| 研究解锁 | 手工做出第一件新组件 | server_room_controller_t2、compute_rack、specialty_red_crystal、research_bench_t3、coolant、order_terminal_t1 | 样品放上研究台，消耗算力，完成后配方永久解锁；冷却不足只停产不损坏 | t2–t3 |
| 算力扩容 | 研究队列排长 | compute_rack、server_room_controller_t2、specialty_red_crystal、coolant | 加机柜加算力，缩短后续研究，冷却液耗量同步上升，预览能看到 | t2–t5 |
| 装配线量产 | 已研究的配方 | assembly_line_controller_t3、line_segment、assembler、research_bench_t3、warehouse | 分段流水，缺料只卡一段，出批间隔由最慢段决定 | t3–t7 |

### 14.5 化工、培养与放射

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 找油到抽油 | 地表渗油 | oil_seep、prospector_t1、oil_field、pump_rig_t1、crude_oil、tank、fluid_pipe_t0…t7 | 渗油提示油田，探测器定位，抽油机按固定序列出油，桶只用于首件 | t1–t3 |
| 蒸馏到分馏 | 原油 | crude_oil、still_t1、tower_controller_t2、tower_layer、light_gas、naphtha、light_oil、heavy_oil、bitumen、residue_oil_k1…k4 | 小型蒸馏釜先取一种，其余存为塔底残油，造高塔后继续分离，不浪费 | t1–t5 |
| 裂解与氢氧 | 重油与水 | heavy_oil、water、electrolyzer_t1、hydrogen、oxygen、chem_controller_t2、light_oil、light_gas | 电解得氢，轻度重度裂解按订单选档，氧可用可排，排空量单列 | t1–t5 |
| 催化剂维护 | 催化床运行满 50 批 | catalyst_bed、catalyst、port_supply、chem_controller_t2 | 每 50 批扣 1 份催化剂，缺料停开新批，物流自动补给 | t2–t6 |
| 聚合物与溶剂 | 树脂藤与石脑油 | specialty_resin_vine、resin、powder_resin、naphtha、solvent、plastic、rubber、acid、fuel_oil、chem_controller_t2 | 早期树脂换塑料与橡胶，后期靠化工结构量产，溶剂与酸液进入洗选和芯片蚀刻 | t0–t4 |
| 分格储存 | 多种化工产物 | compartment_tank_controller_t1、tank_cell_t1、tank、fluid_pipe_t0…t7、sensor_stock | 每格一种流体，预留时绑定，实存预留清零后才释放，满了写明储罐无空格 | t1–t4 |
| 培养罐翻倍 | 稀有特产与菌种 | specialty_frost_moss、culture_sample、culture_controller_t2、nutrient、tank | 接种后每 30 秒翻倍，断供 60 秒减半，每批产量按菌群量锁定 | t2–t4 |
| 源棒更替 | 铀矿与源棒 | ore_uranium、powder_uranium、ingot_uranium、source_rod_t1、source_chamber、source_rod_depleted、hazard_plate | 多根源棒错开放入，按半衰期整段减半，衰竭后回收铀碎粉，守恒 | t2–t4 |
| 束能窗口 | 手动开加速器 | beam_controller_t4、accelerator_t1、regulator、signal_switch | 手动盯窗口，装调节器后呈锯齿循环无人值守，高级加速器缩短冷启动 | t4–t7 |
| 并行化工与选矿 | 单格设备占地过多 | chem_controller_t2、ore_complex_controller_t2、blueprint_<结构> | 同族多种工艺合进一座结构，不打折只省地方 | t2–t6 |

### 14.6 覆盖核对

- 第 1 至 13 节每一行的 id 或 id 族都至少出现在上表的一个循环里。展开类 id 以 `<…>` 或 `_tN` 形式出现，例如十六种矿石都经「首件金属线」与「直接熔炼到选矿升级」的 `ore_<矿石>` 覆盖，各矿石的专属去向见 ore。
- 纯装饰条目：`industrial_lamp`、`catwalk`、`stripe_floor`、`tier_plaque`、`floor_grate`、`pipe_rack`、`hazard_plate`（后者另兼作放射区标识），只在「车间布置与外观」与「源棒更替」中出现，不参与任何配方与判定。
- 占位条目：`generator`、`battery` 只沿用登记，玩法见发电类，在「能量与线缆约束」中仅作供电来源出现。
- 单格设备 `press`、`lathe_t1`、`wire_drawer_t1`、`former_t1`、`washer_t1` 在规模供应阶段由成型族与选矿族结构接手，但首件和小批量仍有用，见「并行换模」。
- 第三轮：第 15 节的每一行与第 8.2 节新增的三种材料，都至少出现在 14.7 的一个循环里；14.7 的 16 个循环合计后循环总数为 56。

### 14.7 第三轮补充循环

逐个核对参考机制的内容列表后补入的循环，用到的新条目见 [content-supplement.md](content-supplement.md) 第 15 节。跨类 id 以其他类的设计为准。

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- |
| 无电研磨 | 手里有矿石，还没通电 | grindstone、ore_<矿石>、powder_<材料>、fines_<材料>、furnace、hammer | 磨盘右键一次碎一件，产出粉与碎粉，损耗以碎粉返还，粉进炉出锭，不需要任何电力，是首件路线里第一台“机器” | t0 |
| 离心与混合 | 一批混合粉或一桶溶液 | centrifuge_t1…t4、mixer_t1…t4、tailings、solvent、powder_<材料>、separator_t3 | 混合机按声明比例调出浆料与溶液，离心机按声明比例拆回组分，微份守恒；选矿族与化工族把两者作为换模工艺，不必单独建机 | t1–t4 |
| 空分与保护气 | 高温配方想少耗炉衬 | air_separator_t2、nitrogen、oxygen、smelter_controller_t1、port_fluid_in_t1、coolant | 空分机取环境空气得氮与氧，氮通入冶炼炉后同层炉衬多支撑 5 批，氧可排空（单列损耗），不需要取气管；输出口满则空分机停 | t2–t4 |
| 蒸馏水 | 水泵里的普通水 | water_pump_t1、water、still_t1、distilled_water、cooler_t2、wafer_stepper_t3、server_room_controller_t2 | 小型蒸馏釜把水去杂，1,000 毫升水得 900 毫升蒸馏水，其余蒸发并在订单里单列；冷却回路、机房与洁净车间的配方要求蒸馏水，普通水不行 | t1–t4 |
| 研磨球耗材 | 选矿族开启细磨工艺 | ore_complex_controller_t2、grinding_ball、port_supply、ingot_steel、fines_<材料>、tailings | 细磨把洗选段的回收从 1.5 倍升到 1.6 倍，每 40 批扣 1 个研磨球，缺球只停细磨，其余工艺照常，订单写明原因 | t2–t5 |
| 玻璃档位匹配 | 把培养罐或洁净车间改接更高档能量口 | reinforced_glass_t1…t4、shell_window、glass、culture_controller_t2、wafer_stepper_t3、beam_controller_t4、port_energy_t1 | 玻璃位的强化玻璃档位必须支撑能量口档位，否则成形检查报“玻璃档位不足”并高亮那一格；换玻璃不拆结构，失效保留进度 | t1–t7 |
| 组件线量产 | 研究台里已有机壳、控制板、驱动件的配方 | component_line_controller_t3、line_casing_t1…t7、casing_t1、control_board_t1、drive_t1、actuator_t1、fluid_part_t1、research_bench_t3、warehouse | 外壳档位决定能批量做出的组件最高档，一批 4 件，配方比手工装配省 10% 原料；研究前显示所需研究，不隐藏；自动补料从仓库取 | t3–t7 |
| 电路板蚀刻与贴片 | 第 2 代起想用更省的板配方 | substrate、acid、chem_controller_t2、etched_board、smd_part、discrete_part、solder、control_board_t1、assembler | 基板在化工结构里用酸蚀出走线得蚀刻板，贴片元件批量装配后替代分立元件，同一块控制板成本降低，旧分立元件配方照常可用 | t2–t5 |
| 废料销毁与溢出保护 | 排放口或出口满了，又不想停产 | port_void、port_exhaust、soot、tailings、light_gas、order_terminal_t1 | 在蓝图上手动启用销毁口，多出的输出按声明销毁，销毁量逐批记入订单的“销毁损耗”；默认关闭，关闭时满了照旧停批 | t1–t7 |
| 多路取用 | 分格储罐有五六种流体，各格接管太乱 | port_fluid_multi_t1、compartment_tank_controller_t1、tank_cell_t1、fluid_pipe_t0…t7、sensor_stock | 一个多路口同时连全部格子，按流体种类自动选格存取，预留与绑定规则不变，管线从“每格一根”变成“一根” | t1–t4 |
| 源仓屏蔽建造 | 要把放射源仓搭起来 | source_shield_plate、plate_lead、plate_stainless、source_chamber、source_rod_t1、hazard_plate | 源仓围壁必须是屏蔽板，缺一格不成形、不开工；屏蔽只是结构条件，不设辐射伤害，也不需要穿戴防护 | t2–t4 |
| 流体田接入化工 | 地下发现流体田 | oil_seep、prospector_t1、pump_rig_t1、fluid_crude、fluid_gas、fluid_brine、pump_t2…t6、tower_controller_t2、chem_controller_t2、electrolyzer_t1 | 按世界类的流体田登记取原油、气与卤水，原油进分馏塔，气作化工与燃料原料，卤水由化工结构拆出盐与水；与本类油田的合并方案见 content-notes.md | t1–t5 |
| 催化剂的铂来源 | 催化床快用完催化剂 | separator_t3、tailings、powder_platinum、catalyst、port_supply、chem_controller_t2 | 铂没有矿石块，只能从尾砂的痕量成分分出，所以催化剂的稳定供应倒逼玩家造三级分离机、清尾砂库存 | t3–t6 |
| 合金扩展 | 想要更高导电的接头和更耐热的炉衬 | alloyer_t1、ingot_gold、ingot_silver、ingot_electrum、ingot_nickel、ingot_chromium、ingot_nichrome、liner_t1、wire_electrum | 琥珀金做高导电接头与端口，镍铬做电热元件和二级炉衬发热层，两者都由合金炉按比例混成，微份守恒 | t2–t4 |
| 蓝图旋转、镜像与分层查看 | 场地朝向与蓝图不一致 | blueprint_<结构>、blueprint_blank、shell_t1、port_item_in、port_energy_t1 | 蓝图可旋转与镜像，端口随之换面；投影按层查看，缺格与错放的方块高亮，规则见工具类的蓝图投影设计 | t1–t7 |
| 车间搬迁与里程碑 | 一条产线要整体迁移，或完成一件值得纪念的事 | blueprint_<结构>、order_terminal_t1、warehouse、chest | 用扳手拆下设备保留六面设置，蓝图重新投影成形；首次成形一座结构、首批高阶组件、首次满良率按成就系统记里程碑，里程碑条目归工具类 | t1–t7 |
