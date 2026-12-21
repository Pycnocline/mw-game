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
  logi --> payload[mw-payload]
  machine[mw-machine] --> power
  machine --> logi
  machine --> world
  machine --> save[mw-save]
  machine --> sandbox[mw-sandbox]
  machine --> items[mw-items]
  machine --> payload
  sandbox --> items & world
  vsite[mw-vault-site] --> vault[mw-vault]
  vsite --> world
  vault --> world & items & worldgen[mw-worldgen]
  content[mw-content] --> machine & vault & sandbox & power
```

机器、物流设备、终局设备和魔法设备都通过 `PowerClient` 接入电网。物品与流体的搬运走 `mw-logistics`，方块实体搬运走 `mw-payload`。机器把二者拼起来。库网（`mw-vault`）负责数字存储。库网方块、物品、配方和矿种也由它提供，装配时由宿主选用。

## mw-power　电网

- **做什么**：确定性的电网模拟，分三层：拓扑（谁连着谁）、分配（今天的电给谁）、结算（按毫秒结算能量）。功率是整数单位每秒，能量是毫单位，一毫秒一单位功率恰好一毫单位，余数不丢。
- **公开接口要点**：`Grid`、`build_topology`、`PowerClient`（所有用电或发电设备实现它）、`Allocator`（分配策略可替换）。
- **依赖 / 被依赖**：无依赖；被 `mw-machine`、`mw-logistics`、`mw-content`、`mw-play`（`factory` 特性）、`mw-headless`、`mw-endgame-grid`、`mw-magic`、`mw-power-opt` 以及 `mw-mod-power`、`mw-mod-machine`、`mw-mod-logistics`、`mw-mod-endgame` 使用。
- **负责方**：本方。
- **完成度与缺口**：已接入桌面与运行时。大电网分配性能与热点优化在途（#1049）；线缆容量补全数值待在数据里落实。

## mw-power-opt　可替换的电网分配策略

- **做什么**：按优先级整批分配、同级均摊，可选对等组与水位共享；一次求解自己管所有预留，不改电网也不改上一轮结果。
- **依赖 / 被依赖**：依赖 `mw-power`；被 `mw-mod-power` 与 `mw-mod-machine` 使用。
- **负责方**：外部接手方（#423）。
- **完成度与缺口**：已接入运行时与 `factory` 特性；大基地性能对照与切换优化结合 #1049 推进。

## mw-thermal　热力与可再生发电

- **做什么**：锅炉、热力转换、风、水、太阳等可再生发电的整数结算；外界给环境条件、可用燃料和存储空间，发电量交给调用方接入电网。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-thermal` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#425）。
- **完成度与缺口**：已接入运行时（命令与存档就绪）；桌面方块与界面未接，当前桌面仍用 `mw-machine::solar` 与基础发电机。

## mw-gridstore　储能、抽水蓄能与输电

- **做什么**：整数结算储能柜、蓄能站、长距离输电容量和滑动读数；调用方负责拓扑与世界读写。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-gridstore` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#426）。
- **完成度与缺口**：已接入运行时（命令与存档就绪）；桌面端电池仍用 `mw-machine::power_blocks` 的简化储能。

## mw-reactor　反应堆、堆室与聚变环

- **做什么**：按整数资源量计算三个模块的运行与停机；端口资源由调用方给出，不读世界或电网。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-reactor` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#424）。
- **完成度与缺口**：已接入运行时；桌面端还需 `mw-structure` 蓝图、堆室方块与电网界面适配。

## mw-machine　加工机器

- **做什么**：加工机器按方块实体记录配方、批次、进度和输出预留。`Plant` 按整数毫秒同步推进机器与电网。`Machine` 通过端口和物品接口工作。底座燃料熔炉已于 #1031 解耦到 `mw-sandbox` 与 `mw-play`，本包专注工厂玩法包机器。
- **公开接口要点**：
  - `Machine` / `Batch` / `Recipe`（含流体输入输出、模式）；
  - `MachineView`（界面读机器）、`ItemIo`（外界存取物品）；
  - `MachineFace`：机器与物流线之间**唯一**的适配器；
  - `Factory`：把传送带、流体管作为电网客户端与机器同一个钟运行；
  - `CoolingRack`、`PowerBlocks`（发电机、电池）、`CableMap`；
  - `SourceGate`：抽取设备向外界（如流体田）要量的接缝；
  - `MachinesSave` / `PowerSave`：实现 `Persist`，支持停放与按名恢复。
- **依赖 / 被依赖**：依赖 `mw-power`、`mw-world`、`mw-logistics`、`mw-save`、`mw-core`、`mw-payload`、`mw-items` 和 `mw-sandbox`。被 `mw-content`、`mw-machine-ui`、`mw-demo`、`mw-headless`、`mw-scene`（`workshop` 特性）、`mw-play`（`factory` 特性）及多个 `mw-mod-*` 使用。
- **负责方**：本方（物流与工业线）。
- **完成度与缺口**：已接入桌面 `factory` 特性与运行时。`tier1.json` 含 6 台一级机器、2 种发电机、1 种储能，另有 `chem1.json` 5 台化工机器。Issue #15（右键配置各面、确认生产请求）仍开着；大网与工厂调度性能结合 #1049 跟进。

## mw-logistics　箱罐、管线与标签

- **做什么**：无图形的物流部件：箱、罐、物品管、传送带、流体管、泵、岔口、打标机与管线标签（分组、过滤、优先级）。全部整数（物品件数、毫升、毫秒），只看调用方给的游戏时间。**不销毁货物**：接收方满了就在原处等。
- **公开接口要点**：`Stack`、`Blocked`（停工原因）、`belt` / `conduit` / `fluid` / `pipes` / `pump` / `route` / `store` / `tag*` 各模块、`voxel` 把方块摆放转成管网。
- **依赖 / 被依赖**：依赖 `mw-world`、`mw-power`、`mw-payload`；被 `mw-machine`、`mw-machine-ui`、`mw-mod-logistics`、`mw-play`（`factory` 特性）使用。
- **负责方**：本方（物流线程）。
- **完成度与缺口**：已接入桌面 `factory` 特性与运行时。物流吞吐优化在途（#1049）；逐段限速与拆管掉落（#22）、标签系统（#236）、自动制作（#192）仍待完善。

## mw-pathfind　物流路由与优化

- **做什么**：独立计算管网最快路径并按出口限额分配货物，输入是普通图快照。
- **依赖 / 被依赖**：无项目内依赖；被 `mw-mod-automation` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#427）。
- **完成度与缺口**：已接入运行时（供 `base:automation` 寻路命令使用）；尚未替换桌面 `mw-logistics` 内的路由实现。

## mw-vault　库网

- **做什么**：联网存储的无图形核心：通道分配、存储盘、优先级存取、外部容器、隔离口和供电。全整数，不用随机或计时。规则见 `docs/design/logistics/storage-network.md`、`fluid-network.md`。
- **依赖 / 被依赖**：依赖 `mw-world`、`mw-worldgen`、`mw-items`。被 `mw-vault-site`、`mw-content`、`mw-mod-vault`、`mw-mod-worldext`、`mw-play`（`vault` 特性）使用。
- **负责方**：本方（库网线程）。
- **性能约束**：`Vault` 用 `index::Index` 决定存取顺序，不逐盘扫描。`container_mut` 与 `store_mut` 返回凭据，放手时按新内容重新登记。制作引擎用到期时刻的最小堆推进，只处理受影响的任务。
- **历史裁剪**：制作引擎保留最近 4,096 个已结束任务及其操作编号，随身终端保留最近 1,024 次操作结果，隧道通过量保留 10 秒。被裁掉的操作编号再次提交时按新操作处理，进行中的任务不裁剪。
- **完成度与缺口**：核心和桌面接线已完成（默认启用 `vault` 特性）。`tools/gen_vault_data.py` 生成库网方块表、160 个物品和 161 条配方，`vault_ores` 提供两种共振晶矿的生成规格。

## mw-vault-site　库网落到世界

- **做什么**：把方块摆放（线缆、控制核、设备）翻译成 `mw-vault` 能算的布局，保管盘架里的盘，盘架状态编成字节由调用方存取。不含窗口、输入和存档文件格式。
- **依赖 / 被依赖**：依赖 `mw-vault`、`mw-world`；被 `mw-mod-vault` 与 `mw-play`（`vault` 特性）使用。
- **负责方**：本方。
- **性能约束**：`Site` 缓存通道结果和盘架名单，只在库网方块变化后重算。`Racks::net` 就地修改盘，每张用过的网络保留一份索引，装卸盘时同步。摆放变化后由接线模块调用 `Racks::retarget` 清理旧索引，刚断开的最多留 4 份供接回时沿用。
- **完成度与缺口**：已接入桌面 `vault` 特性与运行时。

## mw-steward　自动管家

- **做什么**：根据库存和注入的配方信息判断自动化规则，输出建议操作，由宿主在当前所有者权限下提交；本包不读写世界。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-automation` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#505）。
- **完成度与缺口**：已接入运行时（`base:automation` 库存监听与提醒）；桌面界面未接。

## mw-endgame　终局巨构规则核心

- **做什么**：天体解析炉、催化熔炉、分层储能塔、致密压缩与微粒收集的批次、进度、余量与缺口原因。整数毫秒，不读世界与电网，库存、供电、成形由调用方传入。
- **依赖 / 被依赖**：无依赖；被 `mw-endgame-grid`、`mw-mod-endgame` 使用。
- **负责方**：本方。
- **完成度与缺口**：已接入运行时（经 `mw-mod-endgame` 接入 `mw-headless`）；桌面方块、物品与成形结构未接。

## mw-endgame-grid　终局设备接电网

- **做什么**：把 `mw-endgame` 接成 `PowerClient`（满额拿到电才走进度），储能塔接成电网里的一个 `Store`（加层、拆层保护、充满与耗尽时刻）。字节快照由上层按方块位置存。
- **依赖 / 被依赖**：依赖 `mw-endgame`、`mw-power`；被 `mw-mod-endgame` 使用（接入 `mw-headless`）。
- **负责方**：本方。
- **完成度与缺口**：已接入运行时；桌面没有方块与界面。

## mw-magic　谐质线内核

- **做什么**：魔法线（可选第二条成长路线）的规则：谐谱与按配方推导、析谐炉（输出保护）、谐锅、区域谐场与谐场塔、注谐稳定度与进度、谐能发电与防套利检查。物品用字符串键。
- **依赖 / 被依赖**：依赖 `mw-power`；被 `mw-mod-magic` 使用（接入 `mw-headless`）。
- **负责方**：本方。
- **完成度与缺口**：已接入运行时；桌面内容数据、方块接线与界面未接。

## mw-rites　仪式与注入

- **做什么**：仪式、注入进料、生质祭坛与超限规则；通过定长整数向量与谐质内核交换数据，不直接引用内核。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-magic` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#440）。
- **完成度与缺口**：已接入运行时（经 `mw-mod-magic`）；桌面界面与方块未接。

## mw-industry 与 mw-machine::orders　最早的两条产线

- **mw-industry**（约 470 行）：M0 参考模型，单冲压加单装配，事件逐个推进，是回放验收的“答案”。只依赖 `mw-core`，被 `mw-simulator` 使用，`mw-machine::orders` 的测试拿它对照。
- **mw-machine::orders**（原 mw-factory，约 880 行，已并入 mw-machine）：M1 有限物资产线：多单、加工、运输、交期、存档校验。沿用 M0 的配方类型，由调用方给时间和五条连接。依赖 `mw-core`。被 `mw-demo`（浏览器原型）与 `mw-scene`（仅在可选特性 `workshop` 下）使用。
- **负责方**：本方。**完成度**：M0、M1 验收通过，是 CI 里“工业回放快检”的对象。它们不接入体素世界里的机器线（`mw-machine`），两条线是并行的：前者验证“订单与交期”，后者承载真正的沙盒玩法。后续是否合并两条线是一个待讨论的架构问题（见 [status.md](status.md) 的待决事项）。
