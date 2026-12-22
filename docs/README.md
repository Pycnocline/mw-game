# 文档索引

所有项目文档都在本目录。新增文档先按下表选目录，再在对应目录的索引里补一行。仓库根目录只保留入口文档：`README.md`、`ARCHITECTURE.md`、`ROADMAP.md`、`VISION.md`、`CONTRIBUTING.md`、`AGENTS.md`。

产品定位见[决策 0007](decisions/0007-platform-and-dlc.md)：mw-game 是方块沙盒底座，上面运行模组；工业工厂是其上的大型玩法包，先底座后工厂。

## 目录规则

| 目录 | 放什么 | 命名 |
| --- | --- | --- |
| [decisions/](decisions/) | 已作出的架构与方向决策，一份一个结论 | `NNNN-主题.md`，四位编号全仓库唯一，只增不改号 |
| [design/](design/) | 玩法与系统设计，按类别分子目录（见下） | 小写英文短横线；类别目录自带 `README.md` 做索引 |
| [standards/](standards/) | 对所有模块生效的工程标准与检查表 | `主题.md` |
| [guides/](guides/) | 面向开发者的做法说明：协作、开发工具、装配与回放 | `主题.md` |
| [overview/](overview/) | 内部模块总览与现状盘点，依据某个提交生成，数字会过期 | 见 [overview/README.md](overview/README.md) |
| [reports/](reports/) | 一次性的验收与测量记录，写明依据的提交，不随代码更新 | `主题-Issue号.md` |
| [tasks/](tasks/) | 任务分组表等工作清单 | `主题.md` |

规则：

1. 编号文件只出现在 `decisions/`。其他目录不用四位编号开头，避免和决策编号冲突。
2. 文档不放在 `docs/` 根目录，除本索引外。
3. 链接一律用相对路径，移动文件时同一个提交里修好所有引用。`python3 -B tools/check_doc_links.py` 检查全仓库，CI 会运行它。
4. 内容过时就在文首加“位置说明”或“状态”提示，写明现在以哪里为准，不要悄悄保留旧说法。
5. 文档里不写第三方作品的名称。

## design/ 的类别

| 目录 | 内容 |
| --- | --- |
| [design/foundation/](design/foundation/README.md) | 底座、宿主、联机、玩家检查点和世界存档 |
| [design/simulation/](design/simulation/) | 工业模拟草案、M1 单线工厂规则、联网制作验收 |
| [design/industry-core/](design/industry-core/) | 工业核心：材料、化学、电路、研究 |
| [design/power/](design/power/) | 电力 |
| [design/logistics/](design/logistics/) | 物流与存储 |
| [design/world/](design/world/) | 世界与区域 |
| [design/bio/](design/bio/) | 农业与生物 |
| [design/magic/](design/magic/) | 魔法 |
| [design/endgame/](design/endgame/) | 终局 |
| [design/tools/](design/tools/) | 工具、装备与建造 |
| [design/art/](design/art/) | 美术与资源包 |
| [design/web/](design/web/) | 网页控制台与离线结算 |
| [design/content/](design/content/) | 跨类别的内容框架 |
| [design/principles.md](design/principles.md) | 设计原则 |
| [design/confirmed-decisions.md](design/confirmed-decisions.md) | 内容清单已确认取舍 |

## 常用入口

- [十万台机器共网的线程对照与复现方法](reports/shared-grid-935.md)
- [十万台机器共用环网的拆线与接回性能](reports/ring-grid-1049.md)
- [十万格物品管网的空闲成本与内存](reports/pipe-nets-1462.md)
- [十万台机器与一百个电源跨区块拆放电缆](reports/cable-blocks-1049.md)

- 决策：[0001 模拟](decisions/0001-simulation.md) · [0002 运行时](decisions/0002-runtime.md) · [0003 原生客户端](decisions/0003-native-client.md) · [0004 成长](decisions/0004-progression.md) · [0005 底座试玩与操作](decisions/0005-sandbox.md) · [0006 运行内核](decisions/0006-foundation.md) · [0007 底座与工厂 DLC](decisions/0007-platform-and-dlc.md) · [0011 底座统一物理](decisions/0011-unified-physics.md)
- 指南：[协作](guides/collaboration.md) · [开发者工具](guides/devtools.md) · [帧阶段基准](guides/frame-bench.md) · [装配与回放](guides/wiring.md) · [开局试玩脚本](guides/first-line.md) · [自动代玩](guides/autoplay.md) · [显卡耗时测试](guides/gpu-bench.md) · [光影验收景观](guides/lighting-vistas.md)
- 记录：[存档异常场景验收](reports/save-recovery-acceptance.md) · [#792 验收](reports/acceptance-792.md) · [#792 性能](reports/bench-792.md) · [十万台共网连续布局与读取 #939](reports/dense-plant-939.md) · [共网原生快照与联合调度 #941](reports/native-snapshots-941.md) · [十万台共网全量读取优化 #943](reports/grid-read-943.md) · [#933 十万台共网基线](reports/production-networks-933.md)
- 任务：[内容任务分组表](tasks/content-groups.md)
