# 规则库、内容数据与界面模型

本篇收录两类包。

- **玩法与底座规则库**：`mw-genome`、`mw-crops`、`mw-husbandry`、`mw-culture`、`mw-diet`、`mw-research`、`mw-gear`、`mw-wear`、`mw-combat`、`mw-economy`、`mw-claims`、`mw-gates`、`mw-drops`、`mw-payload`。它们的共同形态：无图形、无时钟、整数、不读世界，由调用方给游戏时间、库存和环境。**截至 `e6b6d36`，这一类已全部接入运行时（经 `mw-mod-*` 与 `mw-headless`）或桌面客户端（`mw-play` / `mw-desktop`）**，其中农耕、畜牧、战斗、饮食、领地、掉落物与载荷已直接服务于桌面端。
- **内容与界面**：`mw-content`、`mw-sandbox`、`mw-items`、`mw-ui`、`mw-machine-ui`。这一类已接入桌面与无窗口宿主。

写法同 [modules-world.md](modules-world.md)。下图箭头从提供接口的包指向使用方。

```mermaid
flowchart LR
  genome[mw-genome] --> crops[mw-crops]
  genome --> husb[mw-husbandry]
  genome --> culture[mw-culture]
  payload[mw-payload] --> items[mw-items]
  payload --> machine[mw-machine]
  payload --> logi[mw-logistics]
  items --> ui[mw-ui]
  items --> content[mw-content]
  items --> sandbox[mw-sandbox] --> content
  items --> vault[mw-vault] --> content
  items --> mui[mw-machine-ui]
  ui --> mui
  sandbox --> machine --> content
  items --> machine
  machine --> mui
```

## 玩法与底座规则库

### mw-genome　共用基因与判定
- **做什么**：整数判定、遗传、突变、气候窗口、产出余数累计与品系存档。环境与容量由调用方给，不访问世界。
- **依赖 / 被依赖**：无依赖；被 `mw-crops`、`mw-husbandry`、`mw-culture`、`mw-mod-farm`、`mw-mod-husbandry`、`mw-mod-culture` 与 `mw-play`（`farm` / `husbandry` 特性）使用。
- **负责方**：外部接手方（#418）。**完成度**：已接入桌面默认玩法包与运行时。

### mw-crops　作物与温室
- **做什么**：按游戏时间算作物生长、杂交、野生植物与温室阵列，复用遗传判定与累计器；外界提供环境与库存。
- **依赖 / 被依赖**：依赖 `mw-genome`；被 `mw-mod-farm` 与 `mw-play`（默认特性 `farm`）使用。
- **负责方**：外部接手方（#419）。**完成度**：已接入桌面（G4 默认装配，#1035）与运行时；温室高阶界面待补。

### mw-husbandry　蜂箱、饲养栏与模拟舱
- **做什么**：共用基因组模拟蜂箱与饲养栏的繁育和产出，模拟舱只处理显式投入和周期结算；设备改变投入前，先按旧投入推进到那一刻。
- **依赖 / 被依赖**：依赖 `mw-genome`；被 `mw-mod-husbandry` 与 `mw-play`（默认特性 `husbandry`）使用。
- **负责方**：外部接手方（#420）。**完成度**：已接入桌面（G4 默认装配，#1036，含持久生物繁殖产出闭环）与运行时。

### mw-culture　培养罐与基因实验室
- **做什么**：培养罐产量、实验室作业队列、繁育概率预览，复用遗传与突变定义。
- **依赖 / 被依赖**：依赖 `mw-genome`；被 `mw-mod-culture` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#422）。**完成度**：已接入运行时（命令与存档就绪）；桌面设备接线与界面未接。

### mw-diet　饮食与厨房
- **做什么**：营养、多样性、饮食强度、菜品模板与厨房批量扣料；库存与玩家状态通过输入输出传递。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-diet` 与 `mw-play` 使用（亦接入 `mw-headless`）。
- **负责方**：外部接手方（#421）。**完成度**：已接入桌面底座与运行时；完整厨房与饮食界面待扩充。

### mw-research　研究图与能级成长
- **做什么**：从数据构建研究图，算解锁条件与能级成长，按算力队列推进研究，进度独立保存；不访问机器和世界。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-research` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#428）。**完成度**：已接入运行时；桌面研究界面待随工厂成长阶段接入。

### mw-gear　组装工具
- **做什么**：材料表、部件、耐久/效率/硬度公式、破坏时间、损坏修复与浇铸熔池记账；存档只用 `ToolState::to_bytes` 产生的字节，放进物品附加数据。
- **依赖 / 被依赖**：无依赖（数据文件 `data/materials.json`）；被 `mw-mod-gear` 使用（接入 `mw-headless`）。
- **负责方**：本方（#405）。**完成度**：已接入运行时；基础工具挖掘等级与耐久已由 `mw-items`/`mw-play` 提供（#1026/#1027），组装工具界面未接。

### mw-wear　背包、睡袋与夜间暗度
- **做什么**：分级背包分流、远行包、野外睡袋、夜晚暗度和泛光灯的数值；物品管理、光照渲染和世界交互留给调用者。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-gear` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#441）。**完成度**：已接入运行时；桌面端床铺已提供跳夜与重生（#1032），背包分流与睡袋界面未接。

### mw-combat　战斗与生物
- **做什么**：加载生物定义（`data/mobs.json`），用整数规则处理战斗、盾牌格挡、掉落和生物警戒、基地炮塔；世界状态由调用方给。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-combat` 与 `mw-play`（默认特性 `combat`）使用。
- **负责方**：外部接手方（#437）。**完成度**：已接入桌面（G4 默认装配，#1037/#1039，敌怪沿地表刷出、战斗与掉落闭环）与运行时。

### mw-economy　工分、奖励与任务引导
- **做什么**：工分兑换、奖励袋、奖杯和任务引导；按事件去重结算；物品与配方引用交给注册表调用方验证。数据在 `data/exchange.json`、`data/bags.json`。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-economy` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#438）。**完成度**：已接入运行时；桌面界面未接。

### mw-claims　领地与回家点
- **做什么**：用方块与区块坐标判断领地、队伍权限，按区块柱原子圈地，保护回家引导与冷却；授权结果由调用方执行。
- **依赖**：`mw-world`。**被依赖**：`mw-mod-claims`（桌面端 `claims` 特性与 `mw-headless` 接入）。**边界（#1050）**：启用 `claims` 时个人回家点唯一归 `mw-mod-claims`，世界出生点与传送执行归 `mw-play::admin`，个人重生点归 `mw-play::life`，关闭 `claims` 时的家回退存储在路标域 `mw-mod-waypoints`，详见[职责边界](../design/foundation/map-survey-claims-boundary.md)。

### mw-gates　区域通行与领域隔离
- **做什么**：区域通行资格、门网络与封闭领域规则；只返回通行结果和状态变化，世界转移由调用者做；按游戏时钟推进跨区通行、供能与封印试炼。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-gates` 使用（接入 `mw-headless`）。
- **负责方**：外部接手方（#435）。**完成度**：已接入运行时；桌面端暂无外域与多世界转移。

### mw-drops　掉落物规则（`crates/mw-drops`）
- **做什么**：世界里的掉落物：重力下落、水流推动、玩家吸附拾取、相邻同类合并、超时消失与字节序列化。只通过 `Field` 接口与 `accept` 回调和外界交互，不认识世界和背包。
- **依赖 / 被依赖**：无依赖；被 `mw-mod-drops` 使用（进而接入 `mw-play` 与 `mw-network`）。
- **负责方**：本方。**完成度**：已接入桌面与权威服务端（含停用掉落物保护，#1015）。

### mw-payload　方块实体载荷 codec（`crates/mw-payload`）
- **做什么**：方块实体与物品堆之间搬运内容的通用协议：带域名与版本号的字节载荷（`Payload`，上限 64 KiB）、`BlockEntityPayload` 导入导出 trait、`ItemKeys` 稳定键名映射，以及 `Writer`/`Reader` 编解码原语。载荷内一律写键名不写运行期编号。
- **依赖 / 被依赖**：无依赖；被 `mw-items`、`mw-logistics`、`mw-machine` 使用。
- **负责方**：本方。**完成度**：已接入桌面与运行时。

## 内容数据与物品、界面

### mw-content　内容数据
- **做什么**：`default_items` 将沙盒、区域、工厂和库网声明装成一套完整物品与配方表（356 物品、264 配方）。`data/tier1.json` 与 `data/chem1.json` 提供工厂设备种类和数值（底座燃料熔炉已解耦到 `mw-sandbox`）。设计清单另存为 `data/catalog/*.json`（32 个文件，2695 条），由 `catalog` 的 `check` 和 `expand` 校验跨类引用、展开变体并检查标识归属。
- **依赖 / 被依赖**：依赖 `mw-machine`、`mw-vault`、`mw-sandbox`、`mw-items`、`mw-world` 和 `mw-power`。被 `mw-headless`、`mw-play`（`factory` 特性）、`mw-mod-machine`、`mw-mod-power`、`mw-mod-structure` 使用。
- **负责方**：本方（一级内容）；登记册批量数据由外部接手方做（#442–#449）。
- **完成度与缺口**：一级内容已接入桌面 `factory` 特性与运行时。登记册 2695 条仍为声明数据，见 [content-and-packs.md](content-and-packs.md)。文档注释收紧见 #556。

### mw-sandbox　基础沙盒内容
- **做什么**：`builtin()` 只装入纯底座的物品与配方（**89 个物品、26 条配方**），包含建材、照明、工作台、普通箱子、燃料熔炉（#1031）、可开关木门（#1028）与可跳夜床铺（#1032）。`blocks::register_basic_blocks` 登记底座方块。
- **依赖 / 被依赖**：依赖 `mw-items` 和 `mw-world`；被 `mw-content`、`mw-machine`、`mw-play` 使用。
- **负责方**：本方。**完成度**：已接入桌面底座与完整装配。

### mw-items　物品、背包、合成
- **做什么**：提供物品、背包、合成格、工具挖掘等级与耐久损耗、以及配方的数据模型。`Catalog::default()` 初始为空，`append` 追加外部声明，`build` 生成注册表。存档用字符串标识物品。
- **依赖 / 被依赖**：依赖 `mw-payload`。`mw-sandbox`、`mw-machine`、`mw-vault`、`mw-content`、`mw-ui`、`mw-machine-ui`、`mw-play`、`mw-desktop` 都使用它。
- **负责方**：本方（背包与界面线程）。**完成度**：已接入；工具挖掘等级与耐久条已落地（#1026/#1027）。

### mw-ui　与渲染器无关的界面
- **做什么**：输入是 `UiEvent`，输出是 `DrawList` 和 `UiAction`；后端只需实现 `Painter`。覆盖快捷栏、背包（含耐久条）、熔炉与机器界面框架、配方查询、暂停菜单、世界管理与备份界面（#999）、音频六通道设置（#985）、可达性与手柄绑定（#987/#1003）、联机连接表单与在线玩家列表（#1030）以及标题菜单。所有界面文案已迁入语言包并受 i18n CI 检查（#1001）。
- **依赖 / 被依赖**：依赖 `mw-core`、`mw-items`；被 `mw-machine-ui`、`mw-uipaint`、`mw-desktop` 使用。
- **负责方**：本方。**完成度**：已接入桌面。

### mw-machine-ui　机器界面适配
- **做什么**：把 `mw-machine` 的机器接成 `mw-ui` 的机器界面：打开时把按物品计数的库存摆成格子，操作后把差额写回机器，放不下的退还玩家。物品编号与物品注册表的 `ItemId` 数值一致。
- **依赖 / 被依赖**：依赖 `mw-machine`、`mw-logistics`、`mw-items`、`mw-ui`；被 `mw-desktop`（`factory` 特性）使用。
- **负责方**：本方。**完成度**：已接入桌面 `factory` 特性。
