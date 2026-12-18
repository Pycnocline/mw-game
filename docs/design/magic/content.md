# 魔法类详细内容清单

**状态**　提案，待维护者确认。关联 #163。本文件是总览：列出分册索引、全部玩法循环、上一版“待定”数字的提议、有意不做的内容与数量汇总。逐条清单拆在五个分册里，另有一篇覆盖核对（单文件超过 25,000 字节后拆分）。只列我们自己需要的内容，覆盖面大于单篇设计。

**与本目录的对应**　分册最后一列“来源篇”写本目录文件名（不含 `.md`）。词汇见 `README.md`，数值以各篇设计为准，清单只写一句话作用。本轮新增条目没有对应的独立设计篇，数值带“（提议）”的都是本篇提出，待维护者确认后回写到来源篇。

**覆盖核对**　#205 按参考对象逐个核对内容清单，新增 112 条、16 条玩法循环、11 条“有意不做”，见 [`content-audit.md`](content-audit.md)。

**ID 约定**　全部写作 `base:xxx`，小写下划线，全局唯一。已登记的 `base:workbench`、`base:assembler`、`base:furnace`、`base:generator`、`base:tank`、`base:press`、`base:chest`、`base:warehouse`、`base:cable_t*`、`base:pipe_t*`、`base:fluid_pipe_t*` 等沿用原 id，不在此重复登记。档位后缀沿用 `_t0` 到 `_t9`；本类别只用到 `_t1` 到 `_t5`。

**档位含义**　`t0` 为手工首件，`t1` 起对应 0004 的能级。“t1-t3”表示按 id 规则展开。“—”表示不属于某一能级（谐质、数据标识）。

## 分册索引

| 分册 | 内容 |
| --- | --- |
| [`content-facilities.md`](content-facilities.md) | 第 1 节谐质与基础资源、第 2 节祭坛与仪式方块、第 3 节设施与机器、第 4 节网络线缆与存储、第 5 节自动化设备 |
| [`content-knowledge.md`](content-knowledge.md) | 第 6 节研究与知识物品、第 8 节附魔与升级、第 9 节消耗品、第 10 节材料、第 11 节装饰方块 |
| [`content-gear.md`](content-gear.md) | 第 7 节装备（谐织盔甲、谐导棒与棒头、工装、灌质与蚀钢工具、护符、改装项目、宝珠） |
| [`content-coverage-a.md`](content-coverage-a.md) | 第 12 节谐质传输与网络补充、第 13 节设施与机器补充、第 14 节区域装置与仪式补充、第 15 节研究、图鉴与里程碑 |
| [`content-coverage-b.md`](content-coverage-b.md) | 第 16 节便利装备与刻印、第 17 节材料与作物、第 18 节熬釜药剂补充、第 19 节装饰方块补充 |
| [`content-audit.md`](content-audit.md) | 逐参考对象的覆盖核对、未取到清单说明、新增“有意不做”16 至 26 |

## 玩法循环

每条一行：循环名｜起点｜步骤涉及的 id｜产出与反馈｜解锁档位。id 省去 `base:` 前缀；`{a,b}` 表示逐个展开，`t{1-3}` 表示 t1 到 t3。每个 id 至少出现在一条循环里；只作装饰的归入最后一条“纯装饰与占位”（#205 新增的装饰在其前一条“装饰扩展”）。新增条目的数值均为提议，见文末说明。

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| 首件析谐 | 手头任意物品加一个热源 | `essence_pot`、`essence_vial`、`harmony_scanner`、`research_sample`、`research_log`、`harmony_dust`、`essence_workbench`、`field_surveyor` | 析出谐谱一半、第一份样本；谐谱读取仪与研究笔记显示来源与缺口；谐质瓶搬运；谐工作台用少量谐质做首件手工合成 | t0-t1 |
| 稳定析谐 | 一批废料或重复物品 | `essence_furnace`、`feed_grate_filter`、`feed_mode_switch`、`essence_tank`、`essence_tank_reinforced`、`essence_tank_dense`、`essence_pipe`、`research_essence_basic` | 完整谐谱入罐，投料格白名单与顺序或跳过模式可调；罐满则不开工并说明缺哪种空间 | t1-t3 |
| 研究解锁 | 已登记样本的谐谱合计 | `research_desk`、`research_log`、`research_sample`、`research_{infusion_basic,field_basic,network_link,automation_arm,node_craft,life_altar,ritual_basic,overcharge,merge_equip,augment,replicate,wand_craft,corrupt_alloy,remote_ops,weaving,knowledge_conv,signal_ctrl,free_essence,small_gen,area_device,ritual_adv,trinket,wand_focus,module_adv}`、`research_essence_basic` | 研究台列出还缺哪些谐质、哪些已知物品能提供，确认后解锁并耗固定能量；团队共享进度 | t1-t5 |
| 样本补录 | 已登记的重复物品 | `data_press`、`sample_supplement`、`research_sample` | 8 件同种换 1 份补录样本，每种至多 2 次；把多余材料变成研究进度 | t1 |
| 样本复制 | 稀缺有机材料 | `replicator`、`research_replicate`、`research_sample` | 按 2 倍谐谱复制，每件 6 秒；耗谐质而不生成实体 | t2 |
| 合谐配制 | 四种基谐库存 | `essence_mixer`、`essence_{rigid,flow,blaze,decay}`、`essence_{tough,cast,rust,steam,silt,cinder}` | 两种基谐各 1 合成 2 谐合谐；合谐不可拆回，界面提示用途 | t1 |
| 谐场取用 | 所在区的谐场值 | `essence_tower`、`essence_field_meter`、`field_surveyor`、`charm_sensor`、`charm_pouch`、`research_field_basic` | 每秒固定量转为“流”；读数牌与勘测仪给出当前值、上限与恢复；抽空只降产量不破坏环境 | t1-t2 |
| 谐场扩建 | 差地形的区 | `node_core`、`node_cap`、`stable_core`、`research_node_craft`、`cleansing_cloth`、`resonance_crystal` | 每区至多 2 核，上限 +500、恢复 +3；拆除返还核本身，抹净布清绑定标记 | t3 |
| 注谐首件 | 一件主材和手摆谐罐 | `infusion_pedestal_center`、`infusion_pedestal_side`、`infusion_table_t1`、`infusion_frame_t1`、`research_infusion_basic` | 稳定度预览说明差多少、哪些底座不成对；缺料暂停保留进度 | t0-t1 |
| 注谐布局调优 | 稳定度不够的高阶配方 | `infusion_pedestal_side`、`infusion_layout_card`、`infusion_table_t2`、`infusion_frame_t2` | 副底座对称成对 +10、落单 −15；预设卡记下可行布局，供管道供料口取料 | t2 |
| 注谐自动化阶梯 | 一台手动运转的注谐台 | `infusion_table_t3`、`infusion_frame_t3`、`infusion_arm_t{1-3}`、`infusion_layout_card`、`infusion_pattern`、`essence_supply_port`、`research_automation_arm` | 机械臂摆料，供给口从网络领取已预留谐质，样板让网络对注谐产物整单下单 | t1-t3 |
| 谐质联网 | 多个谐罐难以管理 | `essence_cell_t{1-3}`、`essence_converter`、`essence_terminal`、`essence_filter`、`research_network_link` | 谐质并入存储网络，终端预览缺口并下单；元件有种类与总量双上限 | t1-t3 |
| 谐量信号控制 | 某种谐质经常见底 | `essence_comparator`、`essence_hysteresis`、`essence_demand_link`、`essence_valve`、`research_signal_ctrl` | 比较器出 0-15 信号，滞回开关发出或撤销需求，回传线让析谐炉优先析出所缺谐质 | t1-t2 |
| 失稳与维护 | 高阶注谐产生游离谐 | `essence_free`、`free_essence_vent`、`instability_indicator`、`stabilizer_brick`、`stability_press`、`research_free_essence` | 销毁游离谐才累计失稳，20 预警、40 停机；稳谐砖清零；指示灯与信号可联动停机 | t2 |
| 游离谐囤积到蚀钢 | 储存下来的游离谐 | `essence_free`、`decay_steel_ingot`、`decay_steel_{pickaxe,axe,shovel}_t{4-5}`、`research_corrupt_alloy`、`essence_decay` | 蚀钢副产游离谐、连锁采掘最多 9 格；游离谐 1 修复 50 耐久，形成消耗出口 | t3-t5 |
| 谐质发电 | 过剩的“炽” | `essence_generator`、`essence_blaze`、`decay_stack` | 每谐 4 能量，防套利规则使谐质不能反复循环增能；衰谐堆吃游离谐 | t1-t2 |
| 副产物小发生器 | 产线的石粉、残渣、废渣、温差 | `ash_burner`、`thermal_pile`、`chaff_burner`、`slag_stack`、`beam_relay`、`beam_splitter`、`research_small_gen` | 把副产物变回能量；同种 3 格内产能减半；光束遮挡则整段断开并说明“供电不足” | t1-t2 |
| 生质获取与灌注 | 腐烂食物、作物残渣 | `organic_waste`、`life_essence`、`life_reactor`、`life_altar_core_t{1-3}`、`life_altar_base`、`rune_blank`、`life_altar_rune_{capacity,speed,efficiency,flow}`、`infused_steel_ingot`、`research_life_altar` | 20 毫升每份入釜，祭坛灌注；储量不足暂停保留进度；符文在容量、速度、效率、转入速度间取舍 | t1-t3 |
| 生质账户与区域装置 | 祭坛里的生质 | `life_orb_t{1-3}`、`area_harvester`、`area_planter`、`area_collector`、`area_lighter`、`area_irrigator`、`research_area_device` | 宝珠转入账户，装置启动扣成本、每秒扣维持；账户不足时装置暂停并显示原因 | t1-t3 |
| 灌质装备自修 | 灌质钢锭 | `infused_{pickaxe,axe,shovel,hoe}_t{2-3}`、`repair_paste_infused`、`infused_steel_ingot` | 用后账户余量够则每次扣 5 毫升修 1 点；不足则耐久照降，归零“待修”，修复剂工作台修理 | t2-t3 |
| 环境祭台与仪式 | 祭台周围的植被与方块 | `ritual_altar`、`ritual_circle_r{3,5,7}`、`ritual_circle_mark`、`ritual_offering_stand`、`ritual_trigger`、`ritual_{growth,calm,irrigate,refill,attune,tempo,harvest_boost,field_echo}`、`research_ritual_basic`、`research_ritual_adv` | 环境分决定储量与恢复；仪式只做有益范围效果，预览成本与缺项；半径不足被拒绝并说明 | t1-t3 |
| 熬釜药剂 | 药草与水 | `brew_cauldron`、`herb_bundle`、`constant_water_tank`、`potion_bottle`、`brew_base_{swift,light,hardy,keen,deft,forage}`、`brew_mod_{extend,amplify,spread,concentrate}`、`potion_{swift,light,hardy,keen,deft,forage}` | 6 点容量内自由组合，顺序无关、没有失败，界面实时显示效果；只给效率类增益 | t1 |
| 工具模块与超限 | 一件常规升级到上限的工具 | `module_blank`、`module_slot_tool`、`module_{speed,range,save,yield,smelt,precise,mend}`、`overcharge_table`、`overcharge_{1,2}`、`research_overcharge`、`research_module_adv` | 普通上限 3 级再超限至多 2 级，负荷合计不超 3；拆下返还一半；全耗谐质与电 | t1-t3 |
| 装备合并 | 两件同部位装备 | `merge_table`、`merged_gear_mark`、`research_merge_equip` | 耗韧 20、汽 20，保留两者能力、耗速相加；只能合并一次，可拆分 | t2 |
| 机体改装 | 谐质库存与改装舱 | `augment_pod`、`augment_{night_vision,high_jump,heat_resist,load_ext}`、`research_augment` | 5 个槽按场合切换；卸下返还一半；只给便利项 | t2 |
| 谐织盔甲升级与模块 | 一套一级谐织盔甲 | `harmony_{helmet,chest,legs,boots}_t{1-5}`、`module_slot_armor`、`module_{cushion,gill,pace}` | 逐级替换；每件 2 个模块位；不附带负面状态 | t1-t5 |
| 纺织到工装 | 纤维 | `fiber`、`yarn`、`cloth`、`spinner`、`loom`、`sewing_table`、`dye_vat`、`work_jacket_t{1-3}`、`work_gloves_t{1-3}`、`work_hood_t{1-3}`、`research_weaving` | 4 份纤维成纱、6 卷纱成布；成衣含模块位，可染色 | t0-t3 |
| 谐质选矿增产 | 矿石和刚 | `enrich_table`、`ore_cluster_{iron,copper,tin,lead,gold,zinc,nickel,silver}`、`essence_rigid` | 1 块矿石加刚 4 成矿晶，粉碎得 3 份而非 2 份；订单预览并列两条路线 | t2 |
| 谐导棒装配与棒头 | 杆、板与控制板 | `lathe_wand`、`wand_shaft_{iron,copper,bronze,steel,gold}`、`wand_cap_t{1-3}`、`wand_t{1-3}`、`essence_charger`、`wand_focus_slot`、`wand_focus_blank`、`wand_focus_{mend,grow,gather}`、`research_wand_craft`、`research_wand_focus` | 首件可手工装配；端帽定容量，充谐台补谐；棒头把野外小操作变成谐质消耗 | t0-t3 |
| 护符装配 | 共振晶与布 | `charm_slot`、`charm_{pouch,sensor,magnet}`、`research_trinket` | 2 个护符位、同种不可重复；全是便利项 | t2 |
| 远程操作与产线重构 | 设备贴不上管道 | `relay_port`、`relay_binder`、`machine_mover`、`timed_arm`、`arm_action_card`、`research_remote_ops` | 绑定 16 格内设备某面，搬迁保留全部状态，操作臂执行设备声明的动作 | t2 |
| 同区便利 | 早期用水与分拣 | `freq_chest`、`constant_water_tank`、`research_knowledge_conv` | 同频码至多 4 箱共享 27 格；每区至多 4 个恒流水罐 | t1 |
| 谐质转入工业主线 | 替代成长线的谐质产出 | `stable_core`、`ore_cluster_iron`、`essence_generator`、`infusion_table_t2`、`stabilizer_brick` | 稳频元件、矿晶增产、谐能发电都在配方树与电力路线并列可选；玩家可只走工业主线，也可靠谐质提速，订单面板并列显示耗材与耗时 | t1-t3 |
| 谐质传输扩展 | 多罐、多区谐质难调度 | `essence_pump`、`essence_mirror`、`essence_import_port`、`essence_export_port`、`essence_tank_label`、`essence_tank_linked`、`essence_terminal_portable`、`research_essence_transport` | 泵与镜把谐质送到管道够不着的地方，导入导出口按白名单与目标量搬运，标签防误灌，同频罐共享库存；便携终端随时看存量 | t1-t3 |
| 缺料自动析谐 | 网络里某种谐质见底 | `essence_extract_pattern`、`essence_auto_workbench`、`essence_export_port`、`research_craft_auto` | 析谐样板让网络对库存废料下单析谐，自动谐工作台按样板做需要谐质的配方，缺项只暂停并说明 | t2-t3 |
| 打包与自动合成 | 产线里物品种类多、占格多 | `parcel_packer`、`parcel_unpacker`、`parcel`、`crafting_crate` | 一批物品打成 1 个包裹占 1 格，拆包还原；合成箱把 3×3 有序配方变成无电小件 | t2 |
| 缓转与废料发电 | 产线里的有机废料、落叶 | `slow_transmuter`、`compost_burner`、`leaf_burner`、`stasis_crate`、`research_lattice` | 缓转台零能耗转换方块；腐料炉与落叶炉把废料变能量；保鲜箱存食物，废料去向由玩家取舍 | t1-t2 |
| 元胞阵发电 | 一块 13×13 的空地 | `lattice_core`、`lattice_cell`、`research_lattice` | 手摆初始图形，逐代演化，存活满 5 代的活格产能；没有随机，图形好坏决定产量 | t3 |
| 光束线路调度 | 光束线路越拉越长 | `beam_detector`、`beam_lens_long`、`beam_sink`、`beam_turntable`、`relay_reader` | 探测器出信号，远射透镜拉长段距，泄放口防回堵，转台随信号换线，读数口把贴不上的设备读成信号 | t1-t2 |
| 谐场调谐 | 已放满 2 个谐场核的区 | `node_tuner_cap`、`node_tuner_regen`、`research_field_tune`、`essence_generator_t2` | 按用途在“上限”与“恢复”间二选一，重装可替换；第二级发电机吃下更大的谐质吞吐 | t3 |
| 谐木与谐植 | 一块有谐场的空地 | `harmony_wood_sapling`、`harmony_wood_log`、`harmony_wood_planks`、`wand_shaft_wood`、`crop_seed_{rigid,flow,blaze,decay}`、`harmony_fertilizer`、`mortar_pestle`、`research_harmony_wood` | 谐场不低于上限 25% 才正常生长；树出谐粉与木材，谐植直接收获基谐，研钵让首件阶段不用机器也有谐粉 | t0-t2 |
| 谐合金与织物进阶 | 钢锭与注谐台 | `harmony_alloy_ingot`、`harmony_alloy_block`、`thread_alloy`、`cloth_alloy`、`research_alloy` | 谐合金做盔甲与棒头进阶材料，谐金线布做二三级工装与护符；注谐成本公开 | t2 |
| 生质刻印 | 账户里有余量的生质 | `sigil_{haste,compress,light,grow,water,swim}`、`life_altar_portable`、`life_altar_rune_orb`、`research_sigil` | 手持刻印按次或按秒从账户扣；便携祭坛让灌注可以搬到野外；宝珠符文提高账户上限 | t2-t3 |
| 药草蒸馏与熬釜扩展 | 药草束与水 | `herb_distillery`、`herb_extract`、`clay_jar`、`brew_base_{breath,heat,carry}`、`potion_{breath,heat,carry}`、`research_distill` | 蒸馏出药草精省容量，陶罐让首件阶段就能存水；新增 3 种效率类药效 | t0-t2 |
| 区域整备 | 需要大面积整地、补建、催长 | `area_grower`、`area_placer`、`area_leveler`、`ritual_planner`、`ritual_clear`、`ritual_timber`、`research_area_adv` | 规划杖投影法阵，仪式晴空与伐林做范围效果，三种装置按预设卡补建、整平、催长；缺料暂停并说明 | t1-t3 |
| 野外便利 | 在外面需要临时搭、改、取 | `temp_platform`、`multi_tool_t3`、`wand_focus_{light,swap,fill}`、`module_{fell,survey,step,spring,tread}`、`bag_{pouch,linked,single}`、`charm_{shield,nourish,reach}`、`research_tool_adv` | 踏板与棒头做临时搭建，多用工具与伐木模块减少换工具，收纳袋与同频背包随身存取；护符与模块全是便利项 | t2-t3 |
| 按模板复制 | 稀缺有机材料反复复制 | `replicate_template`、`replicator` | 模板卡免去手工放样本，成本仍是 2 倍谐谱 | t2 |
| 学习与里程碑 | 刚进入魔法线的新玩家 | `harmony_guide`、`milestone_{first_extract,first_infuse,first_wand,network,field_core,altar,ritual,stable_run}` | 图鉴按进度显示条目与缺口，里程碑只提示、不发奖励 | t0-t3 |
| 装饰扩展 | 建造美化 | `deco_{quartz_block,quartz_pillar,quartz_chiseled,float_candle,crystal_block,crystal_slab,aged_brick,aged_cobble,aged_slab,glow_stone,statue,pedestal_skin}` | 无功能，可染色；谐晶方块只是装饰，不加稳定度、不改谐场 | t0-t1 |
| 纯装饰与占位 | 建造美化 | `deco_{stone_brick,glass,lamp,pillar,floor,banner,slab,stairs,wall,chandelier,glyph_floor,crystal_lamp}`、`infusion_frame_t{1-3}` | 无功能，同质材可染色；法阵只认法阵刻线 | t0-t3 |

## 数量汇总

| 节 | 所在分册 | 原有 | 新增 | 条目数 |
| --- | --- | ---: | ---: | ---: |
| 谐质与基础资源 | `content-facilities.md` | 14 | 1 | 15 |
| 祭坛与仪式方块 | `content-facilities.md` | 17 | 9 | 26 |
| 设施与机器 | `content-facilities.md` | 37 | 10 | 47 |
| 谐质与谐场的网络、线缆与存储 | `content-facilities.md` | 11 | 2 | 13 |
| 自动化设备 | `content-facilities.md` | 8 | 1 | 9 |
| 研究与知识物品 | `content-knowledge.md` | 17 | 11 | 28 |
| 装备 | `content-gear.md` | 55 | 15 | 70 |
| 附魔与升级 | `content-knowledge.md` | 7 | 8 | 15 |
| 消耗品 | `content-knowledge.md` | 15 | 6 | 21 |
| 材料 | `content-knowledge.md` | 17 | 3 | 20 |
| 装饰方块 | `content-knowledge.md` | 9 | 6 | 15 |
| 12 节 谐质传输与网络补充（#205） | `content-coverage-a.md` | 0 | 13 | 13 |
| 13 节 设施与机器补充（#205） | `content-coverage-a.md` | 0 | 20 | 20 |
| 14 节 区域装置、仪式与祭坛补充（#205） | `content-coverage-a.md` | 0 | 6 | 6 |
| 15 节 研究、图鉴与里程碑（#205） | `content-coverage-a.md` | 0 | 19 | 19 |
| 16 节 便利装备、刻印、护符、棒头与模块（#205） | `content-coverage-b.md` | 0 | 21 | 21 |
| 17 节 材料、作物与配件（#205） | `content-coverage-b.md` | 0 | 15 | 15 |
| 18 节 熬釜药剂补充（#205） | `content-coverage-b.md` | 0 | 6 | 6 |
| 19 节 装饰方块补充（#205） | `content-coverage-b.md` | 0 | 12 | 12 |
| 合计 | | 207 | 184 | 391 |

## 上一版“待定”数字的提议

以下数字已写入分册并标“（提议）”，等维护者确认或改写。

| 项 | 提议 | 理由 |
| --- | --- | --- |
| 谐质存储元件 2 级 | 8 种、共 8,000 谐 | 与 1 级（4 种、1,000）保持 8 倍总量、种类翻倍的节奏 |
| 谐质存储元件 3 级 | 11 种、共 64,000 谐 | 谐质总共只有 11 种（四基谐、六合谐、游离谐），再多的种类上限没有意义，改为“全收” |
| 生质祭坛 3 级符文位 | 12 个 | 2 级 8 个，3 级加 4 个，配合新增的效率符文、导流符文 |
| 抹净布作用 | 一次性消耗，清除一台装置上的绑定与频码标记（中继口绑定、共享箱频码、谐场核归属），不清除失稳计数，不返还成本 | 失稳计数只能靠稳谐砖清零，避免绕开 `warp-events` 的设计 |
| 储质宝珠 3 级 | 账户上限 125,000 毫升 | 5,000、25,000 之后保持 5 倍 |

## 有意不做

参考内容里有、但我们认为不适合 mw-game 的玩法，按机制归类，理由用自己的话写。

| 编号 | 不做的内容 | 理由 |
| --- | --- | --- |
| 1 | 消耗玩家生命值或宰杀生物来获取资源 | 0004 要求新设备保护玩家；生质改由有机废料转化，见 `life-essence-altar` |
| 2 | 随机附魔、经验等级消耗、附魔失败 | 工具改用模块，超限成本固定且可撤销，见 `enchantment-overcharge` |
| 3 | 对玩家附带负面状态的药剂、诅咒、毒剂 | 药剂只做效率类增益，熬釜没有失败 |
| 4 | 污染、腐化向周围环境扩散 | 代价落在设施失稳上，不作用于玩家与环境，见 `warp-events` |
| 5 | 随机事件、离线惩罚、突发灾变 | 与 0004 的确定性结算冲突；失稳阈值公开 |
| 6 | 研究拼图小游戏与随机灵感 | 研究台直接列出缺口，样本按谐谱合计 |
| 7 | 会自行巡逻、搬运的魔法随从实体 | 实体 AI 的性能与同步成本高，机械臂与操作臂已覆盖自动化需求 |
| 8 | 召唤强敌、仪式首领战、恶魔契约 | 战斗内容归战斗类别统一规划，本类只做有益范围仪式 |
| 9 | 魔法攻击武器与伤害提升装备 | 战斗数值待装备类统一规划；本类装备只给防护、便利与效率 |
| 10 | 玩家变形、生物转化与按外形取能 | 与改装槽的“只给便利”冲突，也难以平衡 |
| 11 | 终局飞行、传送等便利装备 | 交给装备类与远行类，见 `remote-interaction-devices` 第 4 条 |
| 12 | 靠摆花、会枯萎的植物发生器 | 以副产物为燃料加间距规则替代，没有随机和枯萎，见 `flower-mana-network` |
| 13 | 魔法线专属的生物繁育 | 归繁育类别，本类不重复登记 |
| 14 | 第二种能量单位（魔力） | 0004 规定本体只有一种能量单位，发生器全部输出同一单位 |
| 15 | 把谐质拆回基谐、无限转换 | 合谐不可拆回，避免循环套利，见 `essence-power-bridge` |

新增的第 16 至 26 条见 [`content-audit.md`](content-audit.md)。

## 待补与其他类的交界

- **控制板、杆、板、线缆等通用件**：属于电力与装配类别，本类只引用。
- **储能池、农业、食品废料、药草来源**：生质、区域装置、药草束依赖对应类别，交界在那里登记产出。
- **存储网络本体**：元件容量与通道预算以存储类别定稿为准，本篇容量为提议。
- **战斗与防护数值**：谐织盔甲、蚀钢工具、护甲模块的具体数值待装备类统一规划。
- **仪式配方**：当前共 8 种（一阶 3、二阶 3、三阶 2）；供奉物的具体品种待农业与材料类定稿。
- **装饰方块**：待建筑类统一风格后补贴图方案。
- **标记“提议”的条目**：本轮新增和补数的全部数值都需要维护者确认。

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
