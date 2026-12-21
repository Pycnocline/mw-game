# 当前完成度总表

> 下表按 `main` 分支 `e6b6d36` 盘点；其后合入 #1049 电网性能、#1050 勘探/地图边界、#938 分区并行（Sites 分桶、流体田与热模块分片、稳定/测试档与线程预算）、#1045 闪退加固、#1023 服务端诊断与四平台验收，下表尚未逐项重新盘点，由总览跟踪 Issue 续更。运行时装配与回放入口见[玩法装配与回放](../guides/wiring.md)。只有能在桌面客户端实际操作的内容才计入桌面完成度。

**判定口径**（三档，不含“设计里写了”）

- **已接入桌面**：代码在 `main`，已接入桌面客户端（`mw-desktop` / `mw-play`），默认或对应特性下可用。
- **已接入运行时**：规则库及 `mw-mod-*` 适配已接入 `mw-runtime` / `mw-headless`（命令、存档与回放就绪），但桌面客户端尚未提供方块或界面。
- **未接线 / 未做**：目前没有任何包正式依赖该规则库，或只有设计文档与 Issue。

## 一、对照里程碑（ROADMAP.md）

| 阶段 | 状态 | 说明 |
| --- | --- | --- |
| M0 订单回放 | 已接入 | 9 个场景、57 个检查点，三种调度一致；慢冲压样例另含 2 个场景、11 个检查点 |
| M1 资源与物流 | 已接入 | 有限仓储、两单抢料、取消与读档；浏览器与原生试玩共用 `mw-machine::orders` |
| M1 并行 首次试玩 | 已接入 | 浏览器 `demo/` 与桌面客户端均可玩 |
| M2 远行生产 | 已接入运行时 | `mw-settle` 已接入 `mw-headless --offline-to` 支持追帧与分段存档续跑；桌面端离线结算与完整验收待补 |
| M3 大型基地 | 基线就绪 | `mw-bench` 与 `mw-headless --bench` / `--example shared_grid` 已有实测基线；大网性能与分片优化在途（#938、#1049） |
| 底座试玩路线（决策 0005，定位见 0007） | 已确认 | 决策 0007 确立“先底座后工厂”与底座+联机完成标准，0005 目标已按新定位确认；G0–G4（含 F5/F3、种子、工具耐久、木门、熔炉、床铺、农耕、畜牧、战斗）已完成验收并作为基线参考 |
| 成长路线（决策 0004） | 已确认 | 已确认作为工业工厂玩法包的后续成长目标，排在底座完成之后 |
| 加载速度基线（#1020 / #1038） | 基线已合入 | 已合入无图形加载基线运行器（`client/play/src/bench/`），桌面端实测与优化仍待 #1020 续推 |

## 二、按设计类别（docs/design）

“登记条目”是内容登记册里的条数；“规则库”是对应的无图形包。

| 类别 | 设计篇数 | 登记条目 | 规则库 | 游戏内状态 |
| --- | ---: | ---: | --- | --- |
| 世界与采掘 world | 26 | 361 | `mw-world`、`mw-worldgen`、`mw-fluidfield` 已接入桌面；`mw-oredist`、`mw-ruins`（经 `mw-mod-worldext`）、`mw-survey`、`mw-gates` 已接入运行时；`mw-claims` 已接入 `mw-desktop`（`claims` 特性）与运行时 | 地形、群系、洞穴、矿床、树、流体田、水流、种子建世界已做。区域矿表、遗迹、外域门网络与领地界面待接 |
| 工业核心 industry-core | 18 | 208 | `mw-machine`、`mw-content`、`mw-structure`（`factory` 特性）已接入桌面；`mw-research`（经 `mw-mod-research`）已接入运行时 | 一级 6 台加工机器与早期化工 5 台已做；底座燃料熔炉已解耦至 `mw-sandbox`。研究图界面、材料矩阵、多模式结构待做 |
| 电力 power | 21 | 288 | `mw-power`、`mw-power-opt`（经 `mw-mod-power`）已接入桌面特性与运行时；`mw-thermal`、`mw-gridstore`、`mw-reactor` 已接入运行时 | 电缆分级、发电机、电池已做；配电性能与分配器优化在途（#1049）。热力、抽水蓄能与反应堆界面待做 |
| 物流 logistics | 33 | 160 | `mw-logistics`、`mw-vault`、`mw-vault-site` 已接入桌面；`mw-pathfind`、`mw-steward`（经 `mw-mod-automation`）已接入运行时 | 箱、罐、物品管、传送带、流体管、库网已做；物流性能在途（#1049），标签系统（#236）、自动制作（#192）待补 |
| 农业与生物 bio | 26 | 612 | `mw-genome`、`mw-crops`（`farm`）、`mw-husbandry`（`husbandry`）、`mw-diet` 已接入桌面；`mw-culture` 已接入运行时 | 可选农耕与畜牧玩法包已默认装配并打通种植/繁殖/产出闭环；培养罐与基因实验室界面待接 |
| 魔法 magic | 30 | 386 | `mw-magic`、`mw-rites`（经 `mw-mod-magic`）已接入运行时 | 规则与运行时命令就绪；方块、内容数据与桌面界面未接 |
| 终局 endgame | 12 | 245 | `mw-endgame`、`mw-endgame-grid`（经 `mw-mod-endgame`）已接入运行时 | 规则与电网适配已接入运行时；方块、物品与成形结构未接 |
| 工具与辅助 tools | 62 | 435 | `mw-combat`（`combat` 特性）、`mw-items`、`mw-sandbox`、`mw-ui`、`mw-hudlayout`、`mw-audio*`、`mw-vitals`、`mw-player`、`mw-chat`、`mw-map` 已接入桌面；`mw-gear`、`mw-wear`、`mw-economy` 已接入运行时 | 背包、快捷栏、合成、工具挖掘等级与耐久、木门、床铺、熔炉、敌怪与战斗、音效与六通道混音、可达性与手柄、世界管理与备份已做。组装工具、饰品栏、任务书等界面待接 |
| 网页控制台 web | 7 | — | `mw-chronicle`、`mw-bridge`（经 `mw-mod-chronicle`）与 `mw-headless --console` 已打通本机只读年表与目录投递；`mw-console*`、`mw-board` 未接线 | 本机只读年表与库存查询可用；团队需求板、告警与完整控制台后端待接入 |
| 美术与资源包 art | 4 | — | 资源包运行时加载、默认包、模板与材质合成、图标与命名检查脚本已做；色数上限已放宽（#1041、#1043） | 动画帧、`environment.json`、热重载待做 |

## 三、旧 29 包清单接线进展

#792 盘点时的 29 个零反向依赖规则库（`mw-bench`、`mw-chronicle`、`mw-claims`、`mw-combat`、`mw-crops`、`mw-culture`、`mw-diet`、`mw-economy`、`mw-endgame-grid`、`mw-gates`、`mw-gear`、`mw-gridstore`、`mw-husbandry`、`mw-magic`、`mw-migrate`、`mw-oredist`、`mw-pathfind`、`mw-power-opt`、`mw-reactor`、`mw-research`、`mw-rites`、`mw-ruins`、`mw-session`、`mw-steward`、`mw-structure`、`mw-survey`、`mw-thermal`、`mw-wear`、`mw-wire`）**已全部完成接线**（分别经 `mw-mod-*` / `mw-runtime` / `mw-headless`、`mw-play`、`mw-network` 引入）。

当前 `crates/` 下仍无宿主（零反向依赖）的包仅剩 **5 个**：`mw-board`、`mw-console`、`mw-console-alerts`、`mw-console-auth`、`mw-console-series`。

## 四、当前在途（截至 main `7d521f0`，2026-12-19）

底座完成标准（决策 0007，#1024）：经典方块沙盒式底座加联机最小闭环，不含玩法包与沙盒试玩。收尾清单见 #1048，总览跟踪见 #1017。

- **必做**：#937 多维度（设计与分模块实现）、#1047 WASM 模组接口（单独跟踪）、#1020 加载速度的桌面实机记录。
- **性能**：#1066 统一配电入口（设计 PR #1067）、#1068 十万级规模卡点治理清单、#938 剩余的“电网按连通分量并行”。
- **已完成并关闭**：#1045 闪退加固、#1023 服务端诊断与四平台开服验收、#1049 电网性能、#1050 勘探与地图、领地与出生点边界、#954、#959、#1022、#803。
- **玩法包范围，不计入底座**：#945 设备网、#924 工厂接线复核、各“内容 ·”登记单。

开着的长期 Issue：#15、#22、#205、#556。

## 五、盘点时提出的问题（历史记录）

1. **两条产线是否合并**（均属工厂玩法包）：`mw-machine::orders`（订单与交期，M0/M1 验收用）与 `mw-machine`（沙盒里的真实机器）并行存在。保留作回归场景，还是让前者变成后者的验证视图？
2. **接线节奏**：29 个规则库等接线，先接哪条线？接线要同时做方块、物品、界面、存档，成本远大于规则本身。建议按“能让试玩更完整”排序：热力与储能 → 作物与饮食 → 研究 → 勘探与领地。
3. **两处重复已划分职责（#1050）**：`mw-survey`（勘探知识层与已见集合）与 `mw-map`（地表缓存、聊天坐标与叠加投影；个人路标后来并入 `mw-mod-waypoints`）已完成去重；`mw-claims`（个人回家点与领地）、`mw-play::admin`（世界出生点与传送执行）、`mw-play::life`（个人重生点）与路标域 `mw-mod-waypoints` 的家回退存储的单一来源边界已明确，见[职责边界](../design/foundation/map-survey-claims-boundary.md)。
4. **内容登记册只登记不生效**：2695 条里，哪些进首版？已确认取舍 1 规定首版只做工具类首版优先项，其他类别需要重新排序。
5. **登记册里的 13 个跨类重复 id**（chest、cloth、fiber、freq_chest、gate_controller、hide、loom、rope、specialty_frost_moss、specialty_resin_vine、spinner、warehouse、yarn）**已统一**：每个展开 id 只有一个登记方，其他类别以 `owner` 引用，测试 `catalog_one_owner` 逐一核对，不需要别名迁移。
6. **决策 0004、0005、0006 已于 2026-12-19 确认（历史记录：盘点时为“提案待确认”）**，而代码已按其方向在做，需要正式确认。产品定位已由[决策 0007](../decisions/0007-platform-and-dlc.md)确认：先底座后工厂 DLC，原先“双线并行”的说法作废。
7. **联机**：`mw-wire`、`mw-session`、`network/` 三块各自完成，没有连成一条线；联机版本尚未排期。
8. **技术选型**：渲染器用 wgpu 自研、模拟层保持纯 Rust 的方向已落地，最终是否沿用，负责人尚未明确拍板。
