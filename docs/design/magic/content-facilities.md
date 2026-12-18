# 魔法类详细内容清单（一）资源、祭坛、设施、网络、自动化

**状态**　提案，待维护者确认。关联 #163。本篇为 content.md 的分册，含第 1 至 5 节；总览、玩法循环与取舍见 [`content.md`](content.md)。列含义、id 约定同总览。

## 1. 谐质与基础资源

谐质以流体式资源存放和运输，id 用 `base:essence_*`；样本是登记凭证而非可堆叠材料。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_rigid` | 刚（基谐） | — | 基谐之一，表示结构；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_flow` | 流（基谐） | — | 基谐之一，表示运动；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_blaze` | 炽（基谐） | — | 基谐之一，表示热与能；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_decay` | 蚀（基谐） | — | 基谐之一，表示衰变；谐场塔、析谐炉、谐罐的基本流转单位 | `essence-research` |
| `base:essence_tough` | 韧（合谐） | — | 由刚流各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_cast` | 铸（合谐） | — | 由刚炽各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_rust` | 锈（合谐） | — | 由刚蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_steam` | 汽（合谐） | — | 由流炽各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_silt` | 淤（合谐） | — | 由流蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_cinder` | 烬（合谐） | — | 由炽蚀各 1 谐合成 2 谐；不可拆回基谐 | `essence-research` |
| `base:essence_free` | 游离谐 | — | 高阶注谐的副产物，可储存、运输、做终局材料或燃料；不作用于玩家 | `corruption-tier-gear` |
| `base:life_essence` | 生质 | — | 由有机废料转化的液体，灌注祭坛与区域装置的消耗资源 | `life-essence-altar` |
| `base:research_sample` | 研究样本 | — | 首次析谐某物品登记的样本凭证，团队共享，按谐谱合计解锁研究 | `essence-research` |
| `base:sample_supplement` | 补录样本 | — | 资料机补录出的第二、第三份样本（每种物品至多补录 2 次） | `knowledge-conversion` |
| `base:essence_vial` | 谐质瓶 | t0 | 手提小容器，一瓶 16 谐、只装一种；可倒入谐罐或谐锅，首件阶段搬谐质用（提议） | `essence-research` |

## 2. 祭坛与仪式方块

注谐台沿用 0004 的档位；仪式条目为数据标识，不对应物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:infusion_pedestal_center` | 注谐中心底座 | t0-t3 | 放主材，下方有供料口 | `essence-research` |
| `base:infusion_pedestal_side` | 注谐副底座 | t0-t3 | 每台注谐台周围最多 8 个，按对称成对提高稳定度 | `essence-research` |
| `base:life_altar_core_t1` | 生质祭坛核心 1 级 | t1 | 无符文位，基础储量 10,000 毫升、灌注每秒 20 毫升 | `life-essence-altar` |
| `base:life_altar_core_t2` | 生质祭坛核心 2 级 | t2 | 8 个符文位，可按符文扩容提速 | `life-essence-altar` |
| `base:life_altar_core_t3` | 生质祭坛核心 3 级 | t3 | 12 个符文位，供三级灌注配方（提议） | `life-essence-altar` |
| `base:life_altar_rune_capacity` | 容量符文 | t2 | 祭坛储量 +2,000 毫升 | `life-essence-altar` |
| `base:life_altar_rune_speed` | 速度符文 | t2 | 灌注速度每秒 +5 毫升 | `life-essence-altar` |
| `base:life_altar_base` | 祭坛底座方块 | t1-t3 | 搭建祭坛结构的外壳方块，沿用能级配色 | `life-essence-altar` |
| `base:ritual_altar` | 环境祭台 | t1 | 统计半径 8 格环境方块得出环境分，决定储量与恢复 | `ritual-circles` |
| `base:ritual_circle_r3` | 法阵（半径 3） | t1 | 支持 一 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_r5` | 法阵（半径 5） | t2 | 支持 二 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_r7` | 法阵（半径 7） | t3 | 支持 三 阶仪式的范围法阵 | `ritual-circles` |
| `base:ritual_circle_mark` | 法阵刻线 | t1-t3 | 组成法阵图案的地面方块，数量随半径增加 | `ritual-circles` |
| `base:brew_cauldron` | 熬釜 | t1 | 容量 6 点，一基料加若干修饰，无失败 | `ritual-circles` |
| `base:ritual_growth` | 仪式：催长 | t1-t3 | 加速范围内作物生长（一阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |
| `base:ritual_refill` | 仪式：补谐 | t1-t3 | 为范围内设备一次性补满谐罐（二阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |
| `base:ritual_harvest_boost` | 仪式：丰收 | t1-t3 | 范围内作物下次收获增产（三阶）；仪式配方数据而非物品，列此处便于对照 | `ritual-circles` |
| `base:life_altar_rune_efficiency` | 效率符文 | t3 | 灌注配方的生质消耗每枚 −5%，至多 4 枚生效，结果向上取整（提议） | `life-essence-altar` |
| `base:life_altar_rune_flow` | 导流符文 | t3 | 宝珠向账户转入的速度每枚 +25%，至多 4 枚生效（提议） | `life-essence-altar` |
| `base:ritual_offering_stand` | 供奉台 | t1 | 摆放仪式所需供奉物的台座，每座法阵至多 4 座，供奉物在仪式开始时一次消耗（提议） | `ritual-circles` |
| `base:ritual_trigger` | 仪式引信 | t1 | 手持，选定法阵与仪式后启动，并从环境祭台扣除储量；界面先预览成本与缺项（提议） | `ritual-circles` |
| `base:ritual_calm` | 仪式：安宁 | t1 | 一阶；范围内 10 分钟不再刷新敌对生物，只作用于范围、不作用于玩家；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:ritual_irrigate` | 仪式：润泽 | t1 | 一阶；范围内耕地一次性保湿并补满灌溉；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:ritual_attune` | 仪式：蓄备 | t2 | 二阶；为范围内玩家携带的谐导棒各补满一次；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:ritual_tempo` | 仪式：催工 | t2 | 二阶；范围内加工设备 60 秒内速度 +10%，不额外耗能；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:ritual_field_echo` | 仪式：谐场回涌 | t3 | 三阶；本区谐场当前值立即回补上限的 25%，同一区每 30 分钟至多一次；仪式配方数据而非物品（提议） | `ritual-circles` |

## 3. 设施与机器

沿用已有 `base:workbench`、`base:assembler`、`base:furnace`、`base:generator`、`base:tank`、`base:press` 作通用设备，本节只列魔法线新增设备。谐罐为独立 id，不与 `base:tank` 混用。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_pot` | 谐锅 | t0 | 无需供电，热源上析出谐谱一半，4 种各 20 谐 | `essence-research` |
| `base:essence_furnace` | 析谐炉 | t1 | 每件 4 秒、每秒 10 能，析出完整谐谱；9 格投料格 | `furnace-feed-grate` |
| `base:essence_tower` | 谐场塔 | t1 | 按每秒固定量从所在区谐场取用并输出“流” | `essence-research` |
| `base:research_desk` | 研究台 | t1 | 列出研究所需样本谐质，确认解锁 | `essence-research` |
| `base:infusion_table_t1` | 注谐台 1 级 | t1 | 手摆谐罐供料，每秒 5 谐（首件） | `infusion-interface` |
| `base:infusion_table_t2` | 注谐台 2 级 | t2 | 接供料口与管道，每秒 10 谐 | `infusion-interface` |
| `base:infusion_table_t3` | 注谐台 3 级 | t3 | 接存储网络并与机械臂全自动运行 | `infusion-interface` |
| `base:essence_tank` | 谐罐 | t1 | 容量 64 谐，一罐一种谐质 | `infusion-interface` |
| `base:essence_tank_reinforced` | 加固谐罐 | t2 | 容量 256 谐，进出速率同普通罐 | `infusion-interface` |
| `base:essence_tank_dense` | 高密度谐罐 | t3 | 容量 1,024 谐，出料每秒最多 2 谐，仅作储备 | `automation-arms` |
| `base:essence_charger` | 充谐台 | t1 | 给谐导棒从谐罐补谐每秒 10，或用电补“流” | `wand-industrial-assembly` |
| `base:essence_generator` | 谐能发电机 | t1 | 只烧“炽”，每谐 4 能量、每秒至多 2 谐 | `essence-power-bridge` |
| `base:data_press` | 资料机 | t1 | 8 件已登记同种物品换 1 份补录样本 | `knowledge-conversion` |
| `base:replicator` | 样本复制舱 | t2 | 复制可复制的有机材料，耗 2 倍谐谱，每件 6 秒、每秒 20 能 | `sample-replication` |
| `base:overcharge_table` | 超限台 | t2 | 把工具模块提到普通上限之上，至多 2 级 | `enchantment-overcharge` |
| `base:merge_table` | 合并台 | t2 | 两件同部位装备合并一次，耗韧 20、汽 20 | `equipment-merge` |
| `base:augment_pod` | 改装舱 | t2 | 多格结构，5 个改装槽 | `body-augment-slots` |
| `base:life_reactor` | 生质反应釜 | t1 | 把有机废料转为生质，每份 20 毫升 | `life-essence-altar` |
| `base:constant_water_tank` | 恒流水罐 | t1 | 不耗能，每秒出水 100 毫升，每区至多 4 个生效 | `knowledge-conversion` |
| `base:freq_chest` | 频码共享箱 | t1 | 同区同频码至多 4 箱共享 27 格库存 | `knowledge-conversion` |
| `base:relay_port` | 中继口 | t2 | 绑定 16 格内同区设备某一面，每台至多被 2 个绑定 | `remote-interaction-devices` |
| `base:machine_mover` | 整体搬迁器 | t2 | 拿起设备并保留全部状态，放下后续跑 | `remote-interaction-devices` |
| `base:timed_arm` | 定时操作臂 | t2 | 按固定间隔执行设备声明的“使用”动作 | `remote-interaction-devices` |
| `base:ash_burner` | 灰渣炉 | t1 | 燃烧石粉或尾砂，每秒 8 能量 | `flower-mana-network` |
| `base:thermal_pile` | 温差桩 | t2 | 两侧接热冷流体，每 100 度温差每秒 1 能量 | `flower-mana-network` |
| `base:decay_stack` | 衰谐堆 | t2 | 燃烧游离谐，每谐 10 能量，每秒至多 1 谐 | `flower-mana-network` |
| `base:beam_relay` | 光束中继 | t1 | 直线传能，每段最长 12 格，损耗 1/20 带余数 | `flower-mana-network` |
| `base:area_harvester` | 区域收割装置 | t2 | 从储能池或生质账户取用，范围内自动收割 | `life-essence-altar` |
| `base:area_planter` | 区域种植装置 | t2 | 范围内自动种植，同属区域功能装置 | `flower-mana-network` |
| `base:area_collector` | 区域吸附装置 | t2 | 范围内把掉落物吸入指定容器 | `life-essence-altar` |
| `base:spinner` | 纺纱机 | t1 | 4 份纤维得 1 卷纱，2 秒 | `fiber-weaving-equipment` |
| `base:loom` | 织布机 | t1 | 6 卷纱得 1 匹布，6 秒 | `fiber-weaving-equipment` |
| `base:sewing_table` | 缝纫台 | t1 | 8 匹布得 1 件工装外套 | `fiber-weaving-equipment` |
| `base:enrich_table` | 谐质富集台 | t2 | 1 块矿石加刚 4 得 1 簇矿晶 | `fiber-weaving-equipment` |
| `base:lathe_wand` | 棒身车床 | t1 | 把杆车成谐导棒棒身（也可复用通用车床） | `wand-industrial-assembly` |
| `base:stability_press` | 稳谐砖压机 | t2 | 把游离谐等压制成稳谐砖 | `warp-events` |
| `base:node_core` | 谐场核 | t3 | 放置后所在区谐场上限 +500、恢复 +3，每区至多 2 个 | `node-crafting` |
| `base:essence_mixer` | 谐质合成器 | t1 | 两种基谐各 1 谐合成 2 谐合谐，每次 1 秒、耗 5 能；输入输出各走谐质管道，满仓不开工（提议） | `essence-research` |
| `base:essence_workbench` | 谐工作台 | t1 | 合成台，部分配方额外消耗谐质，取自旁侧谐罐或手持谐导棒；谐质不足时只显示缺项、不扣料（提议） | `essence-research` |
| `base:free_essence_vent` | 游离谐泄放口 | t2 | 玩家明确允许后销毁游离谐，每销毁 1 谐使所属注谐台失稳计数 +1，每秒至多 4 谐（提议） | `warp-events` |
| `base:instability_indicator` | 失稳指示灯 | t2 | 贴在注谐台上，亮灯分预警、停机两色，并输出强度 ⌊15×计数÷40⌋ 的信号 | `warp-events` |
| `base:chaff_burner` | 秸秆炉 | t1 | 燃烧作物残渣，每件 20 能量、每秒至多 1 件；与同种发生器的间距规则同灰渣炉（提议） | `flower-mana-network` |
| `base:slag_stack` | 熔渣堆 | t2 | 燃烧冶炼炉渣，每件 30 能量、每秒至多 1 件；间距规则同灰渣炉（提议） | `flower-mana-network` |
| `base:beam_splitter` | 光束分流镜 | t2 | 一入二出，两路各得一半，余数留在镜内并随存档保存；其余损耗规则同光束中继（提议） | `flower-mana-network` |
| `base:area_lighter` | 区域照明装置 | t2 | 范围内暗处按固定间隔补光，自生质账户或储能池取用维持量，只做范围效果（提议） | `life-essence-altar` |
| `base:area_irrigator` | 区域灌溉装置 | t2 | 范围内耕地保持湿润，取用恒流水罐或水管之水，只做范围效果（提议） | `life-essence-altar` |
| `base:dye_vat` | 染色缸 | t1 | 给布与装饰方块染色，只耗染料与水，不耗谐质（提议） | `fiber-weaving-equipment` |

## 4. 谐质与谐场的网络、线缆与存储

`base:cable_t*`、`base:pipe_t*`、`base:fluid_pipe_t*` 沿用；此处只补谐质专用部件。元件第 2、3 级容量为本篇提议，待存储网络类别定稿后以其为准。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_pipe` | 谐质管道 | t1-t3 | 复用 `base:fluid_pipe_t*` 的逐段限速规则，需单独染色标识谐质 | `essence-network-storage` |
| `base:essence_cell_t1` | 谐质存储元件 1 级 | t1 | 4 种、共 1,000 谐 | `essence-network-storage` |
| `base:essence_cell_t2` | 谐质存储元件 2 级 | t2 | 8 种、共 8,000 谐（提议） | `essence-network-storage` |
| `base:essence_cell_t3` | 谐质存储元件 3 级 | t3 | 11 种（四基谐、六合谐、游离谐全收）、共 64,000 谐（提议） | `essence-network-storage` |
| `base:essence_converter` | 谐质转换口 | t1 | 网络与谐罐之间吸入或放出谐质 | `essence-network-storage` |
| `base:essence_supply_port` | 谐质供给口 | t1 | 按设备批次清单领取已预留谐质，每秒上限 20 谐 | `essence-network-storage` |
| `base:essence_terminal` | 谐质终端 | t1 | 显示谐质存量、预览缺口并下单 | `essence-network-storage` |
| `base:essence_field_meter` | 谐场读数牌 | t1 | 显示所在区谐场当前值、上限与每秒恢复 | `essence-research` |
| `base:essence_comparator` | 谐量比较器 | t1 | 输出 ⌊15×量÷容量⌋ 的强度信号 | `signal-essence-automation` |
| `base:essence_hysteresis` | 滞回开关 | t1 | 按上下限向上游发出或撤销需求 | `signal-essence-automation` |
| `base:essence_demand_link` | 需求回传线 | t2 | 把需求信号送至析谐炉跳过模式 | `signal-essence-automation` |
| `base:essence_filter` | 谐质过滤器 | t1 | 装在谐质管道上，只放行白名单内的谐质种类（提议） | `essence-network-storage` |
| `base:essence_valve` | 谐质阀 | t1 | 受信号控制的通断阀，信号强度 ≥1 放行（提议） | `signal-essence-automation` |

## 5. 自动化设备

机械臂按能级成组；其余为无供电的小件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:infusion_arm_t1` | 注谐机械臂 1 级 | t1 | 取主副材摆放底座，每放一件 500 毫秒、每秒 5 能 | `automation-arms` |
| `base:infusion_arm_t2` | 注谐机械臂 2 级 | t2 | 同上，支持 8 副底座与布局预设 | `automation-arms` |
| `base:infusion_arm_t3` | 注谐机械臂 3 级 | t3 | 同上，接存储网络供料 | `automation-arms` |
| `base:infusion_layout_card` | 布局预设卡 | t1-t3 | 记录配方自带的底座布局，保证稳定度 | `automation-arms` |
| `base:feed_grate_filter` | 投料格过滤器 | t1 | 给析谐炉投料格设白名单 | `furnace-feed-grate` |
| `base:feed_mode_switch` | 投料模式开关 | t1 | 顺序或跳过模式切换 | `furnace-feed-grate` |
| `base:relay_binder` | 中继绑定器 | t2 | 手持工具，选定设备面与中继口配对 | `remote-interaction-devices` |
| `base:arm_action_card` | 操作臂动作卡 | t2 | 写入设备声明的可执行动作与间隔 | `remote-interaction-devices` |
| `base:infusion_pattern` | 注谐样板 | t3 | 记录一个注谐配方的底座布局与谐质清单，使存储网络可对注谐产物自动下单（提议） | `automation-arms` |
