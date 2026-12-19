# 客户端、联机与开发工具

本篇收录：`client/` 下的 `mw-scene`、`mw-graphics`、`mw-stream`、`mw-player`、`mw-play`、`mw-uipaint`、`mw-chat`、`mw-map`、`mw-desktop`；联机相关的 `mw-wire`、`mw-session`、`network/`；验证与工具 `mw-bench`、`mw-simulator`、`mw-demo`、`mw-telemetry`、`mw-mcp`；以及网页控制台前端 `web/`。写法同 [modules-world.md](modules-world.md)。

**工作区说明**　`client/` 是**独立的 Cargo 工作区**，用相对路径引用 `crates/` 下的包；`network/` 也是独立工作区，有自己的依赖锁。根工作区（`crates/*`、`apps/*`）不引入图形和网络依赖，所以命令行回放器无需下载这些库。

```mermaid
flowchart TB
  desktop[mw-desktop 窗口与入口] --> play[mw-play 一局游戏]
  desktop --> gfx[mw-graphics wgpu 渲染]
  desktop --> uip[mw-uipaint egui 绘制]
  desktop --> mui[mw-machine-ui] & chat[mw-chat] & map[mw-map] & tel[mw-telemetry]
  play --> stream[mw-stream 流式加载]
  play --> player[mw-player 手感]
  play --> sim[机器 物流 库网 存档 生成 内容 物品]
  stream --> scene[mw-scene 网格格式]
  gfx --> scene
  player --> world[mw-world]
```

## mw-scene　场景与网格格式（`client/src`）

- **做什么**：桌面客户端各包之间的“交换格式”：工场方块、碰撞、线路、版本化存档与只读场景描述（连到 `mw-machine::orders`）；`voxel` 子模块定义区块网格格式（20 字节顶点：局部坐标、面、贴图坐标、纹理层、方块光、天光、环境遮蔽、标志位）、视锥剔除、昼夜与天空参数，以及材质包的纯数据解析（`pack.json`、`blocks.json`）。不含图形库类型，任何网格生成器只要产出 `ChunkMesh` 即可接入。
- **依赖 / 被依赖**：依赖 `mw-machine::orders`、`mw-player`；被 `mw-desktop`、`mw-graphics`、`mw-play`、`mw-stream` 使用。
- **负责方**：本方（渲染线程）。
- **完成度与缺口**：已接入。`environment.json`、动画帧选择与热重载尚未接入。

## mw-graphics　渲染（约 3000 行）

- **做什么**：独占绘制设备、显存、阴影、呈现与截图（wgpu）。地形只上传一次，按修订号更新；按视锥剔除，先画不透明再由远到近画半透明，并绘制天空与雾。着色器来自资源包目录：`voxel.wgsl` 基础档（顶点光照、环境遮蔽、雾），`voxel_high.wgsl` 高档（太阳阴影、体积光束、水面反射）；缺文件或校验失败时回落到内置基础档。
- **依赖**：`mw-scene`。**被依赖**：`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。底层后端的独立替换与真机设备恢复仍待验证（决策 0003 的“独立回退”原则）。

## mw-stream　区块流式加载（约 1400 行，17 个测试）

- **做什么**：围绕玩家流式加载区块：工作线程生成地形、算光照（5×5×5 快照，结果与线程数无关）、生成网格，主线程只做放入世界与收取结果；按环带选择远景细节层级（LOD）。输出 `StreamUpdate`（新网格与待移除的区块键）。
- **公开接口要点**：`ChunkStreamer::update`（每帧按眼位调用）、`world_mut`（编辑入口，下一次 update 自动重建相关网格）、`StreamConfig`、`LodRing`。
- **依赖**：`mw-world`、`mw-scene`。**被依赖**：`mw-play`、`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。主线程“加载新区块时的帧时间尖刺”是当前在途问题（Issue #555，PR #557 按时间预算处理）。

## mw-player　第一人称手感（约 2200 行，33 个测试）

- **做什么**：固定步长（每秒 120 步）移动与体素碰撞、方块射线、挖掘进度、贴面放置、快捷栏，创造飞行与疾跑锁定。参数集中在 `PlayerConfig`。
- **公开接口要点**：世界通过 `VoxelView` 只读访问（`WorldView` 适配 `mw-world`）；玩家**不写世界**，只在 `FrameOutput` 里输出挖开和放置命令，由唯一写入者执行。
- **依赖**：`mw-world`（仅适配器）与 `glam`。**被依赖**：`mw-play`、`mw-scene`、`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。副手格（#527、PR #528）、飞行时右键交互（#540）在途。

## mw-play　一局游戏（约 4900 行，52 个测试）

- **做什么**：把出生点、流式加载、玩家、方块编辑、机器与管线、库网、存档串成**每帧一次**的调用，是所有“游戏逻辑”的汇合处。不含窗口、输入设备和 GPU。
- **公开接口要点**：`VoxelGame::open(存档目录, …)`（有存档就接着玩，没有就新建）、`frame` / `frame_with`（输入 `FrameInput`，输出 `FrameOutput`：相机、网格增删、准星目标、掉落、`opened` 机器、库网终端、提示）、`save`；`Survival` 借用背包实现生存规则；`admin.rs` 放传送、出生点、种子、飞行许可。
- **依赖**　`mw-world`、`mw-worldgen`、`mw-save`、`mw-fluidfield`、`mw-stream`、`mw-player`、`mw-scene`、`mw-machine`、`mw-logistics`、`mw-power`、`mw-vault`、`mw-vault-site`、`mw-items` 等。`mw-play` 通过 `mw-mod-machine` 重新导出 `mw_content::default_items`，供 `mw-desktop` 使用。
- **负责方**：本方。**完成度与缺口**：游戏玩法的主体。已有：方块放拆与掉落、机器与电力方块、管线、容器、流体与下落方块、库网、存档。在途：掉落物模块 `mw-drops`（Issue #561）、装配机与熔炉、工作台（#543–#546）。

## mw-uipaint、mw-chat、mw-map

- **mw-uipaint**：把 `mw-ui` 的绘制命令画成 egui，并把 egui 输入翻译成界面事件；图标经 `IconSource` 提供，默认是平面图标，换材质包图标只换实现。
- **mw-chat**：聊天框与斜杠命令的纯逻辑（消息记录、输入行编辑、命令解析与补全），不依赖任何包。命令表在 `spec`，新增命令要同时改 `command`、`parse`、`spec`。
- **mw-map**：俯视地图纯逻辑：`MapSource` 一列一列读世界、`MapCache` 记已探索的列、`render` 画成 RGBA 像素、`Waypoints` 管理个人路标（及纯底座模式回家点回退）、`parse_coords` 解析聊天坐标、`OverlayMarker` 接收只读叠加投影；北为 -Z，东为 +X。
- 三者都不碰窗口、世界和玩家，由 `mw-desktop` 的 `overlay` 接到游戏上。**负责方**：本方。**边界（#1050）**：勘探图层归 `mw-survey`，详见[职责边界](../design/foundation/map-survey-claims-boundary.md)。

## mw-desktop　窗口与入口（约 4500 行）

- **做什么**：唯一的可执行入口 `mw-game`：窗口循环（winit）、标题主菜单、设置、材质包加载、`overlay`（HUD、聊天、地图、命令执行）、`gameui`（背包与机器界面）、`probe`（遥测）、`--snapshot` 离屏截图、`--smoke` 无图形烟雾测试。每个世界一个存档目录，在用户数据目录的 `worlds/` 下。
- **依赖**：上面所有客户端包加 `mw-ui`、`mw-items`、`mw-machine-ui`、`mw-telemetry`。**负责方**：本方。
- **缺口**：设置里的视野、视距、显示帧率尚未生效（Issue #538、PR #539 在途）。

## 联机与协议

- **mw-wire**（约 1300 行）：区块与实体增量的编解码，校验帧与标识映射，有序接收实体更新；只引用世界数据，不管会话和传输。外部接手方（#430）。未接线。
- **mw-session**（约 950 行）：联机会话的纯状态机，按玩家去重，重连时选择差量或快照；认证、时间、持久事务由宿主负责。外部接手方（#431）。未接线。
- **network/**（独立工作区，约 1400 行）：加密连接原型。QUIC 优先，UDP 不通时回退 TCP + TLS 1.3，两条路径共用服务器身份与指纹验证；失败即停止，不降级明文。命令行服务端只回答一次 `PING`；库调用方可用 `Server::with_snapshots` 发布只读公开区块，单块上限 1 MiB。
- **整体缺口**：联机版本尚未交付；单人、远程联机、独立开服“同一份规则三种运行方式”见 `ARCHITECTURE.md`，目前只实现了第一种。

## 验证与开发工具

- **mw-bench**：确定性回放、状态对照与性能统计框架，具体模拟与计时通过接口传入。外部接手方（#432）。只依赖 `mw-core`。
- **mw-simulator**（`apps/`）：M0 命令行回放器。`cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json` 末行应为 `PASS 9 cases, 57 checkpoints, 3 schedules`；另有 `--at` 查询与 `--bench`。
- **mw-demo**（`apps/` 与 `demo/`）：浏览器原型。同一个 `mw-machine::orders` 编成 WebAssembly，由 `demo/*.js` 渲染；`python3 -B demo/build.py` 构建。
- **mw-telemetry**（约 1400 行）：运行时遥测（帧时间环、分段耗时、计数器、日志环、系统与显卡参数、卡顿检测、只读探针）；**mw-mcp**（`apps/`）把探针转成 MCP 工具供 AI 动态分析，见 `docs/guides/devtools.md`。
- **web/**：网页控制台前端，静态页面，无构建步骤；目前只有前端壳，用 `mock/views.json` 渲染总览与基地页。网关、配对码、告警、离线结算、团队需求板、聊天桥接等后端规则包（`mw-console*`、`mw-settle`、`mw-board`、`mw-bridge`）是在途的交接 Issue（#499–#506）与 PR（#518–#526），尚未合入 main。
