# 工业层：电力、机器、物流、库网、产线

本篇收录：`mw-power`、`mw-power-opt`、`mw-thermal`、`mw-gridstore`、`mw-reactor`、`mw-machine`、`mw-logistics`、`mw-pathfind`、`mw-vault`、`mw-vault-site`、`mw-steward`，终局与魔法线 `mw-endgame`、`mw-endgame-grid`、`mw-magic`、`mw-rites`，以及最早的两条产线验证 `mw-industry`、`mw-machine::orders`。写法同 [modules-world.md](modules-world.md)。

```mermaid
flowchart LR
  power[mw-power 电网]
  opt[mw-power-opt] --> power
  magic[mw-magic] --> power
  eg[mw-endgame-grid] --> power
  eg --> endgame[mw-endgame]
  logi[mw-logistics] --> power
  logi --> world[mw-world]
  machine[mw-machine] --> power
  machine --> logi
  machine --> world
  machine --> save[mw-save]
  machine --> sandbox[mw-sandbox]
  machine --> items[mw-items]
  sandbox --> items & world
  vsite[mw-vault-site] --> vault[mw-vault]
  vsite --> world
  vault --> world & items & worldgen[mw-worldgen]
  content[mw-content] --> machine & vault & sandbox
```

机器、物流设备、终局设备和魔法设备都通过 `PowerClient` 接入电网。物品与流体的搬运走 `mw-logistics`。机器把二者拼起来。库网（`mw-vault`）负责数字存储。库网方块、物品、配方和矿种也由它提供，装配时由宿主选用。

## mw-power　电网（约 1500 行，21 个测试）

- **做什么**：确定性的电网模拟，分三层：拓扑（谁连着谁）、分配（今天的电给谁）、结算（按毫秒结算能量）。功率是整数单位每秒，能量是毫单位，一毫秒一单位功率恰好一毫单位，余数不丢。
- **公开接口要点**：`Grid`、`build_topology`、`PowerClient`（所有用电或发电设备实现它）、`Allocator`（分配策略可替换）。
- **依赖 / 被依赖**：无依赖；被 `mw-machine`、`mw-logistics`、`mw-content`、`mw-play`、`mw-endgame-grid`、`mw-magic`、`mw-power-opt` 使用。
- **负责方**：本方。
- **完成度与缺口**：已接入游戏。设计里的“线缆容量缺口（能级 0、4、6、7）”按相邻倍率补全，是已确认取舍，数值待在数据里落实。

## mw-power-opt　可替换的电网分配策略（约 1500 行）

- **做什么**：按优先级整批分配、同级均摊，可选对等组与水位共享；一次求解自己管所有预留，不改电网也不改上一轮结果。
- **依赖 / 被依赖**：依赖 `mw-power`；未接线（游戏仍用 `mw-power` 的默认分配）。
- **负责方**：外部接手方（#423）。
- **完成度与缺口**：算法与测试完成，未做大基地性能对照，也没有切换开关。

## mw-thermal　热力与可再生发电（约 1700 行）

- **做什么**：锅炉、热力转换、风、水、太阳等可再生发电的整数结算；外界给环境条件、可用燃料和存储空间，发电量交给调用方接入电网。
- **依赖 / 被依赖**：无依赖；未接线。游戏里目前只有 `mw-machine::solar` 的日照曲线和几种发电机。
- **负责方**：外部接手方（#425）。
- **完成度与缺口**：规则完成，未接线。

## mw-gridstore　储能、抽水蓄能与输电（约 1600 行）

- **做什么**：整数结算储能柜、蓄能站、长距离输电容量和滑动读数；调用方负责拓扑与世界读写。
- **依赖 / 被依赖**：无依赖；未接线。
- **负责方**：外部接手方（#426）。
- **完成度与缺口**：规则完成，未接线。游戏里的电池是 `mw-machine::power_blocks` 的简化储能。

## mw-reactor　反应堆、堆室与聚变环（约 1800 行）

- **做什么**：按整数资源量计算三个模块的运行与停机；端口资源由调用方给出，不读世界或电网。
- **依赖 / 被依赖**：无依赖；未接线。
- **负责方**：外部接手方（#424）。
- **完成度与缺口**：规则完成。要上线还需要 `mw-structure` 的蓝图、堆室方块和接电网的适配（类似 `mw-endgame-grid`）。

## mw-machine　加工机器（约 4600 行，46 个测试）

- **做什么**　加工机器按方块实体记录配方、批次、进度和输出预留。`Plant` 按整数毫秒同步推进机器与电网。`Machine` 通过端口和物品接口工作。包内的 `register_machine_blocks` 负责兼容旧世界的方块登记顺序，`append_items` 追加工厂物品与配方。
- **公开接口要点**：
  - `Machine` / `Batch` / `Recipe`（含流体输入输出、模式）；
  - `MachineView`（界面读机器）、`ItemIo`（外界存取物品）；
  - `MachineFace`：机器与物流线之间**唯一**的适配器；
  - `Factory`：把传送带、流体管作为电网客户端与机器同一个钟运行；
  - `Furnace`、`CoolingRack`、`PowerBlocks`（发电机、电池）、`CableMap`；
  - `SourceGate`：抽取设备向外界（如流体田）要量的接缝；
  - `MachinesSave` / `PowerSave`：实现 `Persist`，机器库存、订单、进行中的批次（物品按名称）以及发电机燃料、电池电量按方块位置存；读档时先“停放”，机器方块出现的那一刻取走，不必等区块加载完。
- **依赖 / 被依赖**　依赖 `mw-power`、`mw-world`、`mw-logistics`、`mw-save`、`mw-core`、`mw-payload`、`mw-items` 和 `mw-sandbox`。`mw-content`、`mw-machine-ui`、`mw-mod-worldext`、`mw-play` 等包使用它。
- **负责方**：本方（物流与工业线）。
- **完成度与缺口**：已接入游戏：放下机器方块就有机器，拆掉就还物品，右键打开界面，随帧运转。Issue #15（右键配置各面、确认生产请求）、#84（电缆方块映射为电网节点）、#108（工厂统一 tick）仍开着，说明接线细节还在补。当时的一级内容有 5 台一级机器、2 种发电机、1 种储能，另有 5 台化工机器。现有数值表见[游戏内实际生效的内容](content-and-packs.md)。

## mw-logistics　箱罐、管线与标签（约 4900 行，91 个测试）

- **做什么**：无图形的物流部件：箱、罐、物品管、传送带、流体管、泵、岔口、打标机与管线标签（分组、过滤、优先级）。全部整数（物品件数、毫升、毫秒），只看调用方给的游戏时间。**不销毁货物**：接收方满了就在原处等。
- **公开接口要点**：`Stack`、`Blocked`（停工原因，对应“任何停住的设备都能读出原因”的原则）、`belt` / `conduit` / `fluid` / `pipes` / `pump` / `route` / `store` / `tag*` 各模块、`voxel` 把方块摆放转成管网。
- **依赖 / 被依赖**：依赖 `mw-world`、`mw-power`；被 `mw-machine`、`mw-machine-ui`、`mw-play` 使用；`mw-pathfind` 的测试拿它做对照。
- **负责方**：本方（物流线程）。
- **完成度与缺口**：已接入。标签系统（Issue #236）、逐段限速与拆管掉落（#22）、自动制作（#192）未完成。早期物流设计里的包裹、隧道管理器、长途管线多数还在设计阶段。

## mw-pathfind　物流路由与优化（约 1400 行）

- **做什么**：独立计算管网最快路径并按出口限额分配货物，输入是普通图快照；只在测试里与既有物流寻路对照。
- **依赖 / 被依赖**：无项目内依赖，测试依赖 `mw-logistics`；未接线。
- **负责方**：外部接手方（#427）。
- **完成度与缺口**：算法完成，未替换游戏内的路由。

## mw-vault　库网（约 5300 行，79 个测试）

- **做什么**：联网存储的无图形核心：通道分配、存储盘、优先级存取、外部容器、隔离口和供电。全整数，不用随机或计时。规则见 `docs/design/logistics/storage-network.md`、`fluid-network.md`。
- **依赖 / 被依赖**　`mw-world` 提供方块登记，`mw-worldgen` 提供通用矿种规格，`mw-items` 提供物品与配方接口。`mw-vault-site`、`mw-content`、`mw-mod-vault`、`mw-mod-worldext`、`mw-play` 等包使用它。
- **负责方**：本方（库网线程）。
- **完成度与缺口**　核心和接线已完成。`tools/gen_vault_data.py` 生成库网方块表、160 个物品和 161 条配方，`vault_ores` 提供两种共振晶矿的生成规格。原计划将流体网络、远程终端、自动制作与模式盘列入后续工作，见 #157。

## mw-vault-site　库网落到世界（约 1100 行）

- **做什么**：把方块摆放（线缆、控制核、设备）翻译成 `mw-vault` 能算的布局，保管盘架里的盘，盘架状态编成字节由调用方存取。不含窗口、输入和存档文件格式。
- **依赖 / 被依赖**：依赖 `mw-vault`、`mw-world`；被 `mw-play` 使用。
- **负责方**：本方。
- **完成度与缺口**：已接入。

## mw-steward　自动管家（约 950 行）

- **做什么**：根据库存和注入的配方信息判断自动化规则，输出建议操作，由宿主在当前所有者权限下提交；本包不读写世界。
- **依赖 / 被依赖**：无依赖；未接线。
- **负责方**：外部接手方（#505）。
- **完成度与缺口**：规则引擎完成，未接线，对应网页控制台的“自动管家”。

## mw-endgame　终局巨构规则核心（约 2100 行，32 个测试）

- **做什么**：天体解析炉、催化熔炉、分层储能塔、致密压缩与微粒收集的批次、进度、余量与缺口原因。整数毫秒，不读世界与电网，库存、供电、成形由调用方传入。
- **依赖 / 被依赖**：无依赖；被 `mw-endgame-grid` 使用。
- **负责方**：本方（Issue #404）。
- **完成度与缺口**：五项规则核心已合入。方块、物品、内容数据与成形结构的接线（Issue #404 余项）未做。

## mw-endgame-grid　终局设备接电网（约 1300 行）

- **做什么**：把 `mw-endgame` 接成 `PowerClient`（满额拿到电才走进度），储能塔接成电网里的一个 `Store`（加层、拆层保护、充满与耗尽时刻）。字节快照由上层按方块位置存。
- **依赖 / 被依赖**：依赖 `mw-endgame`、`mw-power`；未接线。
- **负责方**：本方。
- **完成度与缺口**：适配完成，没有方块与界面。

## mw-magic　谐质线内核（约 960 行，9 个测试）

- **做什么**：魔法线（可选第二条成长路线）的规则：谐谱与按配方推导、析谐炉（输出保护）、谐锅、区域谐场与谐场塔、注谐稳定度与进度、谐能发电与防套利检查。物品用字符串键。
- **依赖 / 被依赖**：依赖 `mw-power`（析谐炉与发电走 `PowerClient`）；未接线。
- **负责方**：本方（Issue #403）。
- **完成度与缺口**：内核完成；内容数据、方块接线、界面在后续批次。

## mw-rites　仪式与注入（约 1100 行）

- **做什么**：仪式、注入进料、生质祭坛与超限规则；通过定长整数向量与谐质内核交换数据，不直接引用内核。
- **依赖 / 被依赖**：无依赖；未接线。
- **负责方**：外部接手方（#440）。
- **完成度与缺口**：规则完成，未接线。

## mw-industry 与 mw-machine::orders　最早的两条产线

- **mw-industry**（约 470 行）：M0 参考模型，单冲压加单装配，事件逐个推进，是回放验收的“答案”。只依赖 `mw-core`，被 `mw-simulator` 使用，`mw-machine::orders` 的测试拿它对照。
- **mw-machine::orders**（原 mw-factory，约 880 行，已并入 mw-machine）：M1 有限物资产线：多单、加工、运输、交期、存档校验。沿用 M0 的配方类型，由调用方给时间和五条连接。依赖 `mw-core`。被 `mw-demo`（浏览器原型）与 `mw-scene`（桌面试玩的工场场景）使用。
- **负责方**：本方。**完成度**：M0、M1 验收通过，是 CI 里“工业回放快检”的对象。它们不接入体素世界里的机器线（`mw-machine`），两条线是并行的：前者验证“订单与交期”，后者承载真正的沙盒玩法。后续是否合并两条线是一个待讨论的架构问题（见 [status.md](status.md) 的待决事项）。
