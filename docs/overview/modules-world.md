# 世界、生成与存档层

本篇收录：`mw-core`、`mw-world`、`mw-worldgen`、`mw-fluidfield`、`mw-oredist`、`mw-ruins`、`mw-save`、`mw-migrate`、`mw-survey`、`mw-structure`、`mw-chronicle`。

**每节的固定写法**　做什么 · 公开接口要点 · 依赖谁 / 被谁依赖 · 负责方 · 完成度与缺口。“负责方”里，“本方”指项目内的主线开发线程，“外部接手方”指按交接 Issue（编号写在括号里）交给独立实现方的包，接线仍由本方做。

```mermaid
flowchart LR
  world[mw-world]
  worldgen[mw-worldgen] --> world
  worldgen --> fluid[mw-fluidfield]
  fluid --> save[mw-save]
  save --> world
  migrate[mw-migrate] --> save
  survey[mw-survey] --> save
  structure[mw-structure] --> world
  oredist[mw-oredist] --> worldgen
  oredist --> fluid
  ruins[mw-ruins] --> world
  ruins --> worldgen
```

## mw-core

- **做什么**：整套整数时间轴（游戏毫秒）和 M0 回放用的共享定义，只有 46 行。
- **依赖 / 被依赖**：无依赖；被 `mw-industry`、`mw-machine::orders`、`mw-bench`、`mw-simulator` 使用。
- **负责方**：本方。
- **完成度**：够用。注意它属于最早的 M0 线，体素世界一侧不用它。

## mw-world　体素世界核心（约 6900 行，101 个测试）

- **做什么**：体素世界的数据与基础规则：方块注册、区块存储、加载规划、变更事件、天光与彩色方块光传播、流体模拟、方块状态与形状、逐面与合并面网格、远景粗网格（LOD）、方块光色调、多盒子模型方块（线缆、管道、机器用）。
- **公开接口要点**：
  - `BlockRegistry` / `Registry`：按编号查方块属性；编号是 32 位。
  - `BlockAccess`：只读查询方块；`World`：持有区块并发出变更事件，唯一写入口是 `set_block`。
  - `ChunkSource`：按区块坐标提供初始内容，地形生成和存档都实现它。
  - `ChunkMesher`：把区块变成纯顶点数据，渲染器消费。
  - `FluidSim`、`LodMesher`（接缝用 `CoarseView`）、`TintField`、`Shape::Parts`。
- **依赖 / 被依赖**：不依赖任何项目内的包。被 16 个包依赖（生成、存档、机器、物流、玩家、流式加载、场景、桌面等），是依赖图的根。
- **负责方**：本方（世界与渲染线程）。
- **完成度与缺口**　核心稳定，测试覆盖较广。方块编号 32 位，调色板与状态编码独立，目前的编码在几十万种方块的量级会遇到上限，需要时再改。`mw-world` 提供通用的 `BlockDef`、`Registry` 和 `BlockRegistry`。基础沙盒、工厂和库网方块分别由 `mw-sandbox`、`mw-machine` 和 `mw-vault` 登记。

## mw-worldgen　地形与世界生成（约 4600 行，67 个测试）

- **做什么**：从种子按区块生成地形、群系、洞穴（隧道、深处空腔、裂谷）、洞穴植物、矿床、稀有矿团、树木、地表花草、岩层，并搜索出生点。只用整数运算，结果由种子、生成器版本、坐标决定，与线程数和加载顺序无关。
- **公开接口要点**　生成器实现 `mw_world::ChunkSource`，高度、气候、矿床来源和各生成阶段可通过 trait 替换。`Palette::with_rare_ores` 接受调用方按固定顺序传入的 `Vec<RareOre>`，默认列表为空。`LatticeFields` 实现 `FieldMap`（48×48 田格）。`FluidMarkerStage` 在轻质气体田和水田地表放标记。
- **依赖 / 被依赖**　依赖 `mw-world`、`mw-fluidfield`。`mw-play`、`mw-vault`、`mw-mod-worldext`、`mw-oredist`、`mw-ruins` 等使用它。
- **负责方**：本方。
- **完成度与缺口**：已接入游戏。区域矿表（`mw-oredist`）和遗迹（`mw-ruins`）还没接到这里；新世界预设一类的“区域环境”设计（`docs/design/world`）尚未落成代码。

## mw-fluidfield　地下流体田（约 370 行）

- **做什么**：一块田的种类、初始储量、基础产率；产率随储量衰减到维持产量，停抽后缓慢恢复。
- **公开接口要点**：`Field`、`FieldMap`（哪里有田）、`Ledger`（当前储量，`cycle` 按周期结算，`draw` 取量）、`LedgerSave`（接 `mw-save`）。
- **依赖 / 被依赖**：依赖 `mw-save`；被 `mw-worldgen`、`mw-oredist`、`mw-play` 使用。机器包不依赖它，接缝在 `mw-play` 的 `wells`（实现 `mw_machine::SourceGate`）。
- **负责方**：本方。
- **完成度与缺口**：已接入，储量走存档域 `fluid-fields`。原油田没有地表标记（设计如此）。

## mw-oredist　区域矿表与矿团分布（约 1800 行，14 个测试）

- **做什么**：按六个区域的矿表计算矿团、散矿和流体田分布，复用地形与流体田类型，只描述新世界预设，旧世界仍由原生成器恢复。
- **依赖 / 被依赖**：依赖 `mw-worldgen`、`mw-fluidfield`；**没有任何包依赖它**。
- **负责方**：外部接手方（#434）。
- **完成度与缺口**：规则完成，未接线。要用时由 `mw-play` 建局时选择预设，把矿表交给生成器。

## mw-ruins　遗迹与浮礁（约 1300 行）

- **做什么**：按种子与环境算遗迹层、浮礁布局和战利品；布局只看输入，不读邻块或共享随机流。地面世界把 `RuinStage` 插在树木之后，浮礁世界用 `island_worldgen`。
- **依赖 / 被依赖**：依赖 `mw-world`、`mw-worldgen`；未接线。
- **负责方**：外部接手方（#433）。
- **完成度与缺口**：算法与测试完成，未接线；战利品需要物品表对接。

## mw-save　世界存档（约 1100 行，12 个测试）

- **做什么**：只存玩家改过的区块（8×8×8 区块一个区域文件，游程编码，整体换名写入，带校验）和元数据（种子、出生点、方块名称表、调用方记录）。方块写名称表，读档按名称换成当前编号，名称表只增不改。
- **公开接口要点**：`ChunkStore`（默认实现 `DirStore`，可整体替换）、`SavedSource`（存过的读档，其余交给生成器）、`WorldMeta`、`Persist` / `StateStore` / `save_all` / `load_all`（方块以外的状态按域名整体存取）、`Writer` / `Reader` / `encode_entries`。损坏的区域文件改名留存，不覆盖。
- **依赖 / 被依赖**：只依赖 `mw-world`；被 `mw-machine`、`mw-play`、`mw-fluidfield`、`mw-migrate`、`mw-survey` 使用。
- **负责方**：本方。
- **完成度与缺口**：已接入游戏，每 30 秒与退出时落盘。格式有版本号；跨版本升级由 `mw-migrate` 负责，但迁移框架尚未接入游戏打开存档的路径。

## mw-migrate　存档版本迁移（约 1500 行）

- **做什么**：在存档边界按版本迁移数据：升级前预检并备份，中断后按日志恢复；具体版本转换与文件提交分开。
- **依赖 / 被依赖**：依赖 `mw-save`；未接线。
- **负责方**：外部接手方（#429）。
- **完成度与缺口**：框架（`Migration` 接口、注册表、事务与恢复）和测试完成；游戏打开存档的路径（`VoxelGame::open`）没有调用它。

## mw-survey　勘探记录与知识层

- **做什么**：玩家勘测图层、知识等级、探测器扫描、勘测卷、已见区块集合与只读查询，按存档接口持久化；不依赖 `mw-world` 或地图绘制。
- **依赖 / 被依赖**：依赖 `mw-save`；由 `mw-mod-survey` 接入运行时。
- **负责方**：本方。
- **边界（#1050）**：个人路标、死亡点、聊天坐标解析与地表瓦片缓存归 `mw-map`，宿主经 `mw_map::OverlayMarker` 单向投影勘探结果，详见[职责边界](../design/foundation/map-survey-claims-boundary.md)。

## mw-structure　多方块结构识别（约 800 行）

- **做什么**：只回答“结构有没有成形、缺哪、端口在哪”：蓝图、四向旋转、伸缩段、缺口报告，方块变化时按事件重新检查。成形后做什么由上层决定。
- **依赖 / 被依赖**：依赖 `mw-world`；未接线。
- **负责方**：本方。
- **完成度与缺口**：识别逻辑完成；蓝图数据和“成形后的机器行为”（堆室、解析炉等）尚未接上。

## mw-chronicle　基地变更年表（约 590 行）

- **做什么**：用整数坐标和方块编号记录基地变化；调用方给已按领地过滤的变更和快照索引，查询只保留每分钟最后一次写入。
- **依赖 / 被依赖**：无依赖；未接线。
- **负责方**：外部接手方（#507）。
- **完成度与缺口**：规则完成，未接线；用于网页控制台“基地历史”一类功能。
