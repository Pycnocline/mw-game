# #792 接线验收记录

本轮从主干 `8b41c73` 继续，保留 `f948433` 的分档配方与 `f8fa1b0` 的架构说明。逐项核对 6 项桌面迁移、9 项首版玩法、9 项扩展玩法和 5 项底座服务。范围是可调用的命令、状态、快照、持久化和宿主接入。新设备的全部图形窗口、跨机登录和公开服务器运营不在本轮验收范围内。

[分项测试](../../apps/mw-headless/src/wiring/matrix.rs)为 28 个注册场景分别输出结果。每项都对照一次推进与固定种子的多次切段，先后使用 1、2、4、8 线程，核对读档前后、终态和重复命令回执。停用一个场景后向其余场景逐个提交真实操作，核对供电、运输守恒和再次存读。系统数与看板项数不同，电力、结构拆成多个场景，存档和联机等服务另有测试。

## 1　桌面工场

迁移前取主干 `84a45a3` 独立构建，仅移入[兼容回放](../../client/play/tests/wiring_replay.rs)的公共导入和 `repeat_sandbox_operations`。迁移前后得到相同摘要。

```text
seed=7 pump=3437 network=true/321 chest=40 tank=700 copper=0/0/6 loose=7
```

下表中的新边界单独断言。旧实现丢失在途货物和重复计入流体余量的行为已修正。

| 序号 | 任务 | 实际操作和判据 |
| ---: | --- | --- |
| 1 | 电网 #838 | [主机断线与复接](../../apps/mw-headless/src/wiring/tests.rs)在 400 毫秒处停工，断电期间不烧燃料。跨档复接再用 600 毫秒完成，总耗能 20,000。第 49 毫秒才接线时首步只用 20。另测[电池和拆机](../../crates/mw-mod-power/tests/block_grid.rs)。 |
| 2 | 加工、熔炉、冷却架和结构 #814 #815 #838 | [桌面窑体](../../client/play/tests/desktop_runtime/mod.rs)验证成形、受电、断电降温、重接、热态和架位重载及重试。[分片优先级](../../crates/mw-mod-structure/tests/shard_priority.rs)验证 10 种内建机器与扩展档位无论先后登记都得到同一份 11 项句柄表，且重复分片和跨类冲突报错。 |
| 3 | 物流 #840 | [桌面拆管](../../client/play/tests/desktop_runtime/mod.rs)保留在途 4 件，重载后仅退一次。[流体回放](../../client/play/tests/desktop_runtime/restore.rs)验证 82 毫秒落盘、99 与 100 毫秒边界和拆管退液。[物流接口](../../crates/mw-mod-logistics/tests)另测标签、箱罐、限速和传送带。 |
| 4 | 库网 #842 | [盘架与访问](../../crates/mw-mod-vault/tests)及[满包退盘](../../client/play/tests/desktop_runtime/restore.rs)核对旧域、断网、跨重启拾取和盘内 321 件。 |
| 5 | 流体田 #843 | [水井](../../crates/mw-mod-fluidfield/tests/wells.rs)和[桌面重载](../../client/play/tests/desktop_runtime/restore.rs)核对种子、余量、抽取、冷却、回灌与工厂同钟。 |
| 6 | 掉落物 #844 | [实体回归](../../crates/mw-mod-drops/tests)验证重力、合并、拾取、停用和旧域字节。[桌面操作](../../client/play/tests/desktop_runtime/mod.rs)实际推进到拾取，拆管后合计 8 件。 |

## 2　首版玩法

| 序号 | 任务 | 实际操作和判据 |
| ---: | --- | --- |
| 7 | [热力 #850](../../crates/mw-mod-thermal/tests) | 锅炉与汽轮机按供给运行，恢复后核对燃料余量和可再生出力。 |
| 8 | [储能 #851](../../crates/mw-mod-gridstore/tests) | 抽蓄、读数与多负载共用输电额度，重复请求不重复分配。 |
| 9 | [农业 #852](../../crates/mw-mod-farm/tests/contract.rs) | 杂交子代能收获，温室缺水后无排产时刻（`None`）、补水后恢复排产并续产，两类野生点分别校验跨档再生时刻与提货。 |
| 10 | [饮食 #853](../../crates/mw-mod-diet/tests) | 厨房扣料、菜品多样性、营养衰减和旧版饱腹度回放。 |
| 11 | [研究 #854](../../crates/mw-mod-research/tests) | 前置与能级约束生效，零算力暂停，在研和已完成项目重投不重复扣样品。 |
| 12 | [勘探 #855](../../apps/mw-headless/tests/terrain.rs) | 正式入口 `scan` 查询种子矿床和流体田。挖空矿床后读数归零，抽取后读数降至 900‰。 |
| 13 | [领地 #856](../../crates/mw-mod-claims/tests) | 队伍权限独立核对。[桌面与旧家](../../client/desktop/src/overlay/home.rs)和[另存](../../apps/mw-headless/tests/terrain.rs)保留既有家、其他玩家、出生点及停用域。 |
| 14 | [装备 #857](../../crates/mw-mod-gear/tests) | 工具磨损与修复、背包过滤、装备架和照明跨时段计费。 |
| 15 | [经济 #858](../../crates/mw-mod-economy/tests) | 工分限额、奖励袋、任务、奖杯和重复领奖，拒绝未授权贡献。 |

## 3　扩展玩法

| 序号 | 任务 | 实际操作和判据 |
| ---: | --- | --- |
| 16 | [饲养 #865](../../crates/mw-mod-husbandry/tests) | 蜂箱、饲养栏和模拟舱按周期出产，受空间和供电限制。 |
| 17 | [培养 #866](../../crates/mw-mod-culture/tests) | 培养、取样、注入，暂停期间不额外消耗原料。 |
| 18 | [反应设备 #867](../../crates/mw-mod-reactor/tests) | 核对供料消耗、温度、缺冷却限制、恢复、停机和禁用读档。 |
| 19 | [战斗 #868](../../crates/mw-mod-combat/tests) | 敌对和精英目标、炮塔用电、换目标，重发命中不重复扣血。 |
| 20 | [仪式 #869](../../crates/mw-mod-magic/tests) | 成分供料后按期完成，未到期拒领，完成后只领一次。 |
| 21 | [终局 #870](../../crates/mw-mod-endgame/tests) | 巨构用能、催化炉在制恢复、产物领取和禁用后续产。 |
| 22 | [世界扩展 #871](../../apps/mw-headless/tests/terrain.rs) | [遗迹、浮礁和矿表](../../crates/mw-mod-worldext/tests)按版本生成。真实旧区块与后续玩家修改优先，缺块沿用存档版本，坏档拒读。 |
| 23 | [区域通行 #872](../../crates/mw-mod-gates/tests) | 门、返程点、权限限制和限时交付。 |
| 24 | [自动化 #873](../../apps/mw-headless/src/wiring/tests.rs) | 调度台读取真实箱内物品、线路方向和余量。断路、可达、满箱阻塞和拆线分别有断言。另验[多段传播](../../crates/mw-mod-logistics/tests/multi_hop.rs)与命令重发返回同一回执（通知去重见第 29 项年表投递）。 |

## 4　底座服务

| 序号 | 任务 | 实际操作和判据 |
| ---: | --- | --- |
| 25 | [存档迁移 #874](../../crates/mw-runtime/tests/persistence.rs) | 正式读档路径执行版本转换，拒读未来版本，缺域不部分提交，停用期间保留原数据，再启用时钟不倒退。 |
| 26 | [离线追帧 #816](../../apps/mw-headless/tests/offline_line.rs) | 固定单线在 25,500 毫秒时实存原料 68、产出 25、在制 1、进度 500 毫秒、交期 60,000 毫秒、耗能 510,000。另验停电、预留边界、[有限预算与重启](../../apps/mw-headless/tests/offline_cli.rs)。 |
| 27 | [联机 #875](../../network/tests/scene_cli.rs) | 两种传输分别启动正式进程，校验票据、区块、可见掉落物、跨协议重试、越权和坏档。命令行只读发布启动时的授权存档，实时差量另由[会话测试](../../network/tests/player_scene.rs)核对。 |
| 28 | [回放与基准 #876](../../apps/mw-headless/src/wiring/matrix.rs) | 28 个注册场景分别对照四档线程摘要。独立生产与地形混合测量分开，见[性能记录](bench-792.md)。 |
| 29 | [年表与通道 #877](../../apps/mw-headless/tests/bridge.rs) | 目录投递先落盘后确认，故障重启续发，同号异内容拒绝覆盖。浏览器按授权读取库存 42，未授权基地隐藏。网页只读，受控命令另走[年表命令入口](../../crates/mw-mod-chronicle/tests)。 |

## 执行结果

本地 Linux x86-64 上逐行运行以上用例。以下数据按运行范围分别列出，复测与全量测试有重叠。

| 检查 | 结果 |
| --- | --- |
| 主工作区格式、静态分析与全测 | 1,411 通过，0 失败。6 项由仓库标明忽略的长时或性能探针未计入。另跑两组订单共 11 个用例、68 个检查点，每例核对三种时序。 |
| 桌面工作区格式、静态分析与全测 | 351 通过，0 失败。 |
| 分档配方与物流边界对齐后复测 | 主机、所有接线包及相关基础包 486 通过，桌面会话和游戏入口 149 通过。桌面基线摘要保持一致。 |
| 独立网络工作区 | 格式与静态分析通过，21 项测试通过。 |
| 工具与资源 | 三个工作区模块边界、命名和资源检查通过。工具测试 70 项通过。 |

## 复核方式

在仓库根目录运行。客户端测试还需要本机的桌面和音频构建依赖。

```sh
cargo test --locked -p 'mw-mod-*' -p mw-runtime -p mw-headless
cargo test --manifest-path client/Cargo.toml --locked -p mw-play --test wiring_replay -- --nocapture
cargo test --manifest-path client/Cargo.toml --locked -p mw-desktop overlay
bash network/check.sh
```

[操作日志与命令](../guides/wiring.md)可复现接电和离线推进。[配方表](../../crates/mw-machine/data/recipes.json)中的三种窑体部件的工作台配方与[桌面热设备参数](../../crates/mw-mod-machine/src/thermal_site.rs)是本次给出的初始值。窑炉暂用单工位、500 度、每批 1,000 毫秒，冷却架 4 格、每件 500 毫秒。示例中的 `furnace_bricks 1`（及 `RackPut`）走受信宿主入口，当前无物品成本、不扣背包；客户端接入窑体窗口后由宿主扣料。
