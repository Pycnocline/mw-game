# 物流类玩法循环补充

**状态**　提案，待维护者确认。关联任务 #205。接续 `content.md` 第 13 节（第 1 至 31 条），本文补第 32 至 53 条。每条一行：循环名｜起点｜步骤涉及的 id｜产出与反馈｜解锁档位。id 沿用展开写法。新增条目均至少出现在一条循环里。

| 序 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| ---: | --- | --- | --- | --- | --- |
| 32 | 缓冲解耦 | 上游一阵猛送、下游处理慢，管线反复堵住 | `base:buffer_chest_t{0..3}`、`base:pipe_extractor`、`base:pipe_t0` | 缓冲箱吃下突发来货，按设定速率匀速放出，管线不再整条停住，探针可看到缓冲余量 | I1 末至 I2 |
| 33 | 机器直插分流 | 两台机器相邻，不想铺管，只想挑着送 | `base:inline_filter`、`base:inline_regulator`、`base:inline_splitter`、`base:inline_recipe_filter` | 直插块夹在设备之间，白名单、每次件数、分份分配、按配方放行各司其职，缺料或被拒时给出原因 | I1 末至 I2 |
| 34 | 定向送货 | 一条管通到岔口，只想固定走其中一路 | `base:pipe_direct`、`base:pipe_fork`、`base:pipe_plug` | 定向管把货固定送到选定一面，要换路时用扳手转向，不必拆管 | I1 末 |
| 35 | 拉取式供料 | 产线最末端的机器老是断料 | `base:transfer_retriever`、`base:transfer_node`、`base:pipe_filter` | 取回节点在机器侧向网内拉料，缺多少拉多少，与推送式的抽送节点互补 | I2 |
| 36 | 过滤抽取与终端入箱 | 同一只箱子里混着多种货，只想抽其中几种，并在干线上就近入箱 | `base:pipe_extractor_filtered`、`base:pipe_sink`、`base:pipe_fork`、`base:filter_card` | 过滤抽取管只取名单内的货，终端管让货在分叉口入箱后不再前行，干线不会被不相干的货塞满 | I1 末 |
| 37 | 液体就地分配 | 有罐里的液体要分给几台设备，不想铺泵与阀 | `base:transfer_node_fluid`、`base:transfer_boost_kit`、`base:fluid_pipe_filter`、`base:fluid_valve` | 液体抽送节点按目的地列表分液，筛管与单向阀挡住串罐与回流，提速件缩短间隔 | I2 |
| 38 | 长途干线 | 两个基地相隔上千格，管线绕不过去 | `base:longhaul_port_{item,fluid}`、`base:longhaul_pipe_{item,fluid}`、`base:part_longhaul_core` | 一对端口加直线长途管，延迟随距离增加但吞吐稳定，沿线不能偷接，适合物料干线 | I3 至 I4 |
| 39 | 吸物清场 | 打怪或爆破后地上掉了一片 | `base:chest_vacuum`、`base:part_vacuum_fan`、`base:filter_card` | 吸物箱按过滤吸入范围内的掉落物，满了自动停，不会把别的东西吸走 | I1 末 |
| 40 | 联箱合成 | 手搓东西总在几个箱子之间来回跑 | `base:bench_linked`、`base:cover_bench`、`base:drawer_hub` | 工作台直接取用相邻容器里的料，成品回箱，省掉搬运，仍是手动合成 | I1 末至 I2 |
| 41 | 抽屉墙进阶 | 抽屉墙越铺越大，连不上、认不清、不好看 | `base:drawer_hub_relay`、`base:drawer_slim_{2,4}`、`base:drawer_gauge_kit_t{0..1}`、`base:drawer_trim`、`base:frame_bench`、`base:tool_label_key` | 延伸件让联柜够得着，薄型柜嵌墙，余量件一眼看满，饰边与外饰台统一外观，钥匙控制是否对外亮出库存 | I2 |
| 42 | 同频共享大宗物料 | 两处基地都要用同一种矿，各存一份总缺货 | `base:freq_barrel`、`base:part_freq_crystal`、`base:barrel_expander` | 同频桶按频码共享一份库存，品种锁防混放，两地取用都从同一桶里扣 | I2 |
| 43 | 展示与防爆 | 想把珍贵物品摆出来看，或把库存放在爆破区附近 | `base:chest_display`、`base:chest_blast`、`base:tank_blast`、`base:part_blast_plate` | 展示箱不开箱就能看到内容，防爆柜与防爆罐在爆炸中完好，库存不散落、不丢 | I1 末至 I2 |
| 44 | 调度扩位与主动整理 | 一个节点想接多个功能，杂箱子也要自动归类 | `base:route_slot_kit`、`base:route_mod_extract_t{0..2}`、`base:route_mod_sweep`、`base:route_mod_terminus` | 扩位件换来更多模块位，抽出与清扫模块把杂箱里的货送回各自的收货点，兜底模块接住没人要的货 | I2 |
| 45 | 联网与手持下单 | 两套调度网想互通，人在外面也想下单 | `base:route_bridge`、`base:route_remote_orderer`、`base:route_desk_block`、`base:route_mod_desk` | 网间桥让两张网共用一个容器，手持请求器与请求桌随时下单，请求台模块仍在节点上 | I2 |
| 46 | 调度账本诊断 | 网络里总有几个节点收不到货，不知道为什么 | `base:route_ledger`、`base:tool_probe` | 账本按节点列出收发量、在途、预留与失败原因，支持按原因排序，一眼找到卡点 | I2 |
| 47 | 程序信号接入 | 程序想读外部信号，或把结果变成信号 | `base:dispatch_signal_{in,out}`、`base:part_signal_port`、`base:dispatch_relay`、`base:dispatch_cluster`、`base:dispatch_console` | 信号口把程序与机器的开关、报警连起来，中继延长挂线，集束让密集处少占位 | I2 |
| 48 | 过滤升级 | 名单越来越长，手动添加太累 | `base:filter_card_tag`、`base:filter_card_snapshot`、`base:filter_card_wide`、`base:filter_card_wear`、`base:filter_card` | 按类别、按样本、更长名单、按磨损四种卡，面件、线槽和调度模块通用，插拔即换 | I1 末至 I2 |
| 49 | 加压与面板 | 线槽里的液体不够用，也想不开箱就看库存 | `base:conduit_fluid_press`、`base:conduit_panel`、`base:conduit_fluid` | 加压流体条加大每段容量与耐温，线槽面板只读列出同线号所连容器的存量 | I2 |
| 50 | 液量定量与读数 | 向设备供液总是多了少了，也不知道罐里还剩多少 | `base:cover_fluid_meter`、`base:cover_readout`、`base:cover_pump_t{0..3}` | 液量定量件让设备吃到的液体正好，读数面件直接把库存印在设备面上 | I1 末至 I3 |
| 51 | 信号启停设备 | 想按库存满不满自动停机 | `base:cover_switch`、`base:cover_signal`、`base:status_lamp` | 信号件读库存，开关件据此启停设备，状态灯显示当前状态，停机不丢货、不丢进度 | I2 |
| 52 | 遥开与遥取 | 基地分散，想在远处直接开一个箱子 | `base:remote_accessor`、`base:remote_window`、`base:remote_port`、`base:locator_chip` | 手持遥取器与方块遥窗开界面，额度与耗电按遥接口计，只供人用，不接管道 | I2 |
| 53 | 弃置有价值的余料 | 余料占坑，想主动清掉，但怕误清 | `base:disposal_bin`、`base:disposal_sink`、`base:overflow_void_kit` | 手动投入才销毁，逐次确认品种，10 件内 60 秒可取回；自动销毁仍只能走溢出销毁件 | I1 至 I4 |
