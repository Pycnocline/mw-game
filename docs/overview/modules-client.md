# 客户端、联机与开发工具

本篇收录：`client/` 下的 `mw-scene`、`mw-graphics`、`mw-stream`、`mw-play`、`mw-uipaint`、`mw-hudlayout`、`mw-audio`、`mw-audio-out`、`mw-chat`、`mw-map`、`mw-net`、`mw-desktop`；共享玩法包 `mw-player`、`mw-vitals`（位于 `crates/`，客户端与无窗口宿主共用）；联机相关的 `mw-wire`、`mw-session`、`mw-network`（`network/`）；无窗口宿主与验证工具 `mw-headless`、`mw-bench`、`mw-simulator`、`mw-demo`、`mw-telemetry`、`mw-mcp`；以及网页控制台前端 `web/`。写法同 [modules-world.md](modules-world.md)。

**工作区说明**　`client/` 是**独立的 Cargo 工作区**（共 14 个包），用相对路径引用 `crates/` 与 `network/` 下的包；`network/` 也是独立工作区，有自己的依赖锁。根工作区（`crates/*`、`apps/*`）不引入图形、声卡和网络传输依赖，所以 `mw-headless` 和 `mw-simulator` 无需下载这些库。

```mermaid
flowchart TB
  desktop[mw-desktop 窗口与入口] --> play[mw-play 一局游戏]
  desktop --> net[mw-net 联机会话门面]
  desktop -. 开发开关 .-> lhost[mw-local-host 本地宿主] --> net & network
  desktop --> gfx[mw-graphics wgpu 渲染]
  desktop --> uip[mw-uipaint egui 绘制]
  desktop --> hud[mw-hudlayout 界面层叠]
  desktop --> audioout[mw-audio-out 声卡后端] --> audio[mw-audio 音效框架]
  desktop --> mui[mw-machine-ui] & chat[mw-chat] & map[mw-map] & tel[mw-telemetry]
  desktop -. claims 特性 .-> runtime[mw-runtime 运行时]
  play --> stream[mw-stream 流式加载]
  play --> player[mw-player 手感]
  play --> vitals[mw-vitals 生命氧气伤害]
  play --> runtime
  play -. 可选特性 .-> sim[机器 物流 库网 农耕 畜牧 战斗]
  net --> network[mw-network] --> wire[mw-wire] & session[mw-session]
  net --> session
  network --> runtime
  headless[mw-headless 无窗口宿主] --> runtime & mods[27 个 mw-mod-*] & bench[mw-bench]
  stream --> scene[mw-scene 网格格式]
  gfx --> scene
  player --> world[mw-world]
```

## mw-scene　场景与网格格式（`client/src`）

- **做什么**：桌面客户端各包之间的“交换格式”：工场方块、碰撞、线路、版本化存档与只读场景描述（可选连接 `mw-machine::orders`）；`voxel` 子模块定义区块网格格式（20 字节顶点：局部坐标、面、贴图坐标、纹理层、方块光、天光、环境遮蔽、标志位）、视锥剔除、昼夜与天空参数、生物插值与渲染数据，以及材质包的纯数据解析（`pack.json`、`blocks.json`）。不含图形库类型，任何网格生成器只要产出 `ChunkMesh` 即可接入。
- **依赖 / 被依赖**：依赖 `mw-player`、`mw-world`，可选特性 `workshop` 引入 `mw-machine`（默认关闭，实现底座与工厂解耦）；被 `mw-desktop`、`mw-graphics`、`mw-play`、`mw-stream` 使用。
- **负责方**：本方（渲染线程）。
- **完成度与缺口**：已接入。`environment.json`、动画帧选择与热重载尚未接入。

## mw-graphics　渲染（约 3000 行）

- **做什么**：独占绘制设备、显存、阴影、呈现与截图（wgpu）。地形只上传一次，按修订号更新；会转动、会移动的结构各有自己的区块表和摆放（`voxel/spaces`），动的时候只换摆放、不重传网格，影子另画一层叠在静止世界的阴影图上；按视锥剔除，先画不透明再由远到近画半透明，并绘制天空、雾、昼夜与天气。着色器来自资源包目录：`voxel.wgsl` 基础档（顶点光照、环境遮蔽、雾），`voxel_low.wgsl` 低档（给入门显卡和核显：晚霞、方块云、近处单次采样阴影、暖色灯火、水面反天空），`voxel_high.wgsl` 高档（同一套天空、光照和水面，另加两层阴影图（近处边缘随距离变虚，远处覆盖到 192 格，`voxel/shadow_layer`）、立体云（`voxel/clouds`，三分之一分辨率）与体积光束）；画质优先的最高档还在测试，在画面设置里选“最高（测试中）”或用启动参数 `--top` 打开，换过去之前先按窗口尺寸试占一次显存（`room.rs`），不够就退回高档，玩家没选过时自动打开自研的时域抗锯齿：不透明物体先写四张几何贴图（`voxel/deferred`，着色器在 `voxel/shaders/top/`；材质包的材质图由 `voxel/surface` 算成法线、缝隙遮蔽和各级粗糙度，`voxel/surface_array` 上传，`relief.wgsl` 画凹凸，`material.wgsl` 算高光、金属、透光和湿面，`reflection.wgsl` 在画面里找倒影，找不到时取天空环境贴图（`voxel/mirror`）），再由一个全屏通道逐像素打光，天空、玻璃和雨画在上面；水面单独一个通道（`voxel/water`）：先复制一份画水之前的颜色和深度，逐像素算折射、水体吸收、倒影和日月碎光（倒影先取把相机翻到水面底下另画的一张，画面里有高低两片水时画两张，见 `voxel/water/planar.rs`；照不到的再从画面里找，最后用天空），波纹大小按同一高度的水面总面积定，水有多浑看四周一百来格里露天水面占几成（`voxel/water/seas.rs`，大海清、浪长，河湖浑、波纹碎），反射出去的那一段也算雾，再写回自己的深度和受光给后面的雾用，波形每帧在显卡上合成；太阳和月亮照进水里时水底有会动的光斑（`voxel/water/caustics.rs`，预先做好的可平铺亮线网，不从水面网格推算）；下雨时近处水面有一圈圈涟漪，远处合成一片发毛；镜头在水里时（`mw-play` 的 `VoxelGame::submerged_at` 判断，经 `mw-scene` 的 `voxel::submerged` 传入）倒影相机反过来翻到水面以上，让水面映出整片水底，雾也换成水的吸收、散射和光柱（`voxel/water/sunk.rs`）；它固定单采样和线性亮度，锯齿要靠时域抗锯齿，天空和所有光照都由 `mw-scene` 的 `voxel::atmosphere`（大气散射）与 `voxel::daylight`（这一刻的日光、月光和天光）给出，亮度单位以正午太阳下的白色方块为 1，由 `voxel/heavens` 传给着色器；雾的浓淡随时辰和天气变（`voxel::mist`，清晨和雨天另有一层漫过山腰的霾），雾、光柱和云影由 `voxel/air` 画，雨天的光柱单独加一层，场景画完后按深度盖上去；离相机最近的八盏灯各有一套六面小阴影图，灯光带方向、影子和灯的颜色（`voxel/lamp_maps`，灯的清单由 `mw-scene` 的 `voxel::lamps` 随区块网格算出），其余的灯仍用方块光；自动曝光常开，光晕开关只管泛光；附加通道可在打光前用 `SceneEffect::light` 读几何贴图；内置各档共用 `voxel/shaders/` 里的帧数据、天空与地表光照，各档只写自己的差异，每项效果的开关见 `voxel/effects.rs`；哪个着色器包能用哪些渲染器功能（线性亮度、立体云图、远处阴影、光柱）写在 `voxel/pack.rs` 的 `Caps`；渲染器之外的模块经 `effect::SceneEffect` 在主通道前、天空前和场景画完后三处插入绘制；缺文件或校验失败时回落到内置基础档。下雨时各档都画雨丝和水花（`voxel/rain`，不带贴图和顶点缓冲），哪些列能淋到由调用方按天光算好传入（`mw-scene` 的 `voxel::rain`；有水的地方落在水面，液面高度由 `VoxelGame::liquid_top` 给出）；阴天程度随 `SkyState` 传给着色器，低档和高档据此收掉直射光、补满云层；地面湿润程度（`SkyState::wet`，雨停后慢慢晾干）同路传入，只有最高档画湿面和积水。场景可按 35% 到 100% 的比例绘制再放大，界面始终是原生分辨率；时域超分用 `wgpu-ffx`，另需像素运动信息（`motion`）和抖动相机（`view`），在 Vulkan 上可用；macOS 13 及以上改用系统自带的实现（尚未在真机验证）；Windows 的 Vulkan 上可选 XeSS-SR（库文件由玩家自备，运行时载入，尚未用真正的库验证）；其他后端或启用失败时改用普通放大。打开光晕与自动曝光后（`set_glow`，设置里默认关），内置高档写线性亮度，由 `post` 在窗口分辨率上做泛光、自动曝光和色调映射再写到窗口；其余档位和资源包自带的高档着色器直接写显示颜色。通道顺序写在 `scene.rs` 开头。
- **依赖**：`mw-scene`。**被依赖**：`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。底层后端的独立替换与真机设备恢复仍待验证（决策 0003 的“独立回退”原则）。

## mw-stream　区块流式加载

- **做什么**：围绕玩家流式加载区块：工作线程生成地形、算光照（5×5×5 快照，结果与线程数无关）、生成网格，主线程只做放入世界与收取结果；按环带选择远景细节层级（LOD）。输出 `StreamUpdate`（新网格与待移除的区块键）。加载时间基线工具已覆盖无图形流式装载测量（#1020 / #1038）。
- **公开接口要点**：`ChunkStreamer::update`（每帧按眼位调用）、`world_mut`（编辑入口，下一次 update 自动重建相关网格）、`StreamConfig`、`LodRing`。
- **依赖**：`mw-world`、`mw-scene`。**被依赖**：`mw-play`、`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。加载速度桌面实测与进一步优化由 #1020 跟进。

## mw-player　第一人称手感（`crates/mw-player`）

- **做什么**：固定步长（每秒 120 步）移动与体素碰撞、方块射线、工具挖掘等级与速度倍率、挖掘进度、贴面放置、快捷栏，创造飞行与疾跑锁定。参数集中在 `PlayerConfig`。
- **公开接口要点**：世界通过 `VoxelView` 只读访问（`WorldView` 适配 `mw-world`）；玩家**不写世界**，只在 `FrameOutput` 里输出挖开和放置命令，由唯一写入者执行。
- **依赖**：`mw-world`（仅适配器）与 `glam`。**被依赖**：`mw-play`、`mw-scene`、`mw-desktop`。**负责方**：本方。
- **完成度与缺口**：已接入。挖掘等级与工具倍率已随 #1026 合入。

## mw-vitals　生命、氧气与伤害（`crates/mw-vitals`）

- **做什么**：玩家生命值、氧气和伤害规则：整数点数、整数毫秒，不依赖任何包。宿主（`mw-play`）每帧传入 `Surroundings` 与经过的毫秒数，返回伤害事件；护甲与盾牌先经 `mw-combat` 计算实际伤害后再传入。设计上不设饿死机制，`env_can_kill` 为假时环境伤害最多打到 1 点。
- **依赖 / 被依赖**：无依赖；被 `mw-play` 使用。
- **负责方**：本方。**完成度**：已接入桌面。

## mw-play　一局游戏（`client/play`）

- **做什么**：把出生点、流式加载、玩家、生命状态、方块编辑、环境昼夜天气、底座燃料熔炉、木门、床铺（跳夜与重生点持久化）、生物台账、可选玩法包与存档串成**每帧一次**的调用，是所有“游戏逻辑”的汇合处。不含窗口、输入设备和 GPU。
- **编译期特性（底座解耦）**：默认特性 `default = ["factory", "vault", "farm", "husbandry", "combat"]`；关闭后可作为纯底座运行。`factory` 引入 `mw-content`、`mw-machine`、`mw-logistics`、`mw-power`、`mw-fluidfield` 与对应 `mw-mod-*`；`vault` 依赖 `factory` 并引入库网；`farm`、`husbandry`、`combat` 分别接入农耕、畜牧与战斗玩法包。
- **主要模块**：除核心 `game`/`game_step`/`game_interact`/`saving` 外，包含底座燃料熔炉（`furnaces*`）、木门（`doors.rs`）、床铺与重生（`life.rs`/`hunger.rs`/`base_state.rs`）、环境与天气（`environment.rs`）、生物台账与插值（`actors*`）、扩展钩子与玩法包调度（`pack.rs`/`pack_ctx.rs`/`pack_dispatch.rs`/`packs/`）、联机远程区块适配（`remote.rs`），以及无图形加载基线运行器（`bench/`，#1038）。
- **公开接口要点**：`VoxelGame::open(存档目录, …)`、`frame` / `frame_with`（输入 `FrameInput`，输出 `FrameOutput`）、`save`；`Survival` 实现生存规则；`admin.rs` 放传送、出生点、种子、飞行许可。
- **依赖 / 被依赖**：核心依赖 `mw-world`、`mw-worldgen`、`mw-save`、`mw-migrate`、`mw-runtime`、`mw-sandbox`、`mw-items`、`mw-diet`、`mw-mod-diet`、`mw-mod-drops`、`mw-stream`、`mw-player`、`mw-vitals`、`mw-scene` 等；被 `mw-desktop` 使用。
- **负责方**：本方。**完成度与缺口**：G0–G4 基线已合入并通过验收测试。加载优化与存档崩溃加固在途（#1020、#1045）。

## mw-hudlayout　界面层叠与遮挡框架（`client/hudlayout`）

- **做什么**：纯逻辑界面层级、遮挡与输入归属框架（#1044）。每帧新建 `Stage`，按固定顺序 `reserve` 固定 HUD、`place` 可避让浮层，输出 `paint_order` 与 `topmost_at`，并用 `Focus` 决定鼠标与键盘归属。不依赖 egui 或任何项目包。
- **依赖 / 被依赖**：无依赖；被 `mw-desktop` 使用。
- **负责方**：本方。**完成度**：已合入并接入桌面。

## mw-audio 与 mw-audio-out　音效框架与声卡后端（`client/audio`、`client/audio-out`）

- **做什么**：
  - `mw-audio`（纯逻辑、无依赖）：四层音效框架——事件与材质类别（`Sound`/`Surface`）、资源包映射表与开放声音登记表（`SoundTable`/`SoundRegistry`）、六通道混音与冷却限流（`Mixer`/`Channel`）、播放接口（`Backend` 与记录器 `Recorder`）；默认包用录音剪成的音效，缺音频文件时退回 `synth` 合成音。
  - `mw-audio-out`：`mw_audio::Backend` 的 rodio 声卡实现，读取资源包 `sounds/` 下的 16 位 PCM WAV，并支持 `FallbackSpeaker` 在无声卡或设备断开时热回退至无声模式（#1002）。
- **依赖 / 被依赖**：`mw-audio` 无依赖，被 `mw-audio-out`、`mw-desktop` 使用；`mw-audio-out` 依赖 `mw-audio`，被 `mw-desktop` 使用。
- **负责方**：本方。**完成度**：已接入桌面（含雨雷音效与六通道设置）。

## mw-uipaint、mw-chat、mw-map

- **mw-uipaint**：把 `mw-ui` 的绘制命令画成 egui，并把 egui 输入翻译成界面事件；图标经 `IconSource` 提供，默认是平面图标，换材质包图标只换实现。
- **mw-chat**：聊天框与斜杠命令的纯逻辑（消息记录、输入行编辑、命令解析与补全），不依赖任何包，文案已迁入语言包（#1001）。命令表在 `spec`，新增命令要同时改 `command`、`parse`、`spec`。
- **mw-map**：俯视地图纯逻辑：`MapSource` 一列一列读世界、`MapCache` 记已探索的列、`render` 整张画成 RGBA 像素、`FollowMap` 边走边补像素（结果与整张重画相同）、`parse_coords` 解析聊天坐标、`OverlayMarker` 接收只读叠加投影；北为 -Z，东为 +X。
- 三者都不碰窗口、世界和玩家，由 `mw-desktop` 的 `overlay` 接到游戏上。**负责方**：本方。**边界（#1050）**：勘探图层归 `mw-survey`，详见[职责边界](../design/foundation/map-survey-claims-boundary.md)。

## mw-desktop　窗口与入口（`client/desktop`）

- **做什么**：唯一的可执行入口 `mw-game`：窗口循环（winit）、标题主菜单、世界管理与自动备份、设置（含音频六通道、可达性、手柄改键）、联机连接表单与在线玩家列表、材质包加载、生物与环境渲染、`overlay`（HUD、聊天、地图、命令执行）、`gameui`（背包、熔炉与机器界面）、`sfx`、`probe`（遥测）、`agent`（`--agent` / `MW_AGENT=1` 代理控制：经 `mw-telemetry` 扩展邮箱在主线程处理查询、跨帧动作、合成键鼠与 PNG 截图）、滚动日志与崩溃诊断、`--snapshot` 离屏截图、`--smoke` 无图形烟雾测试。
- **编译期特性**：`default = ["factory", "vault", "farm", "husbandry", "combat", "claims", "gamepad"]`；`claims` 额外引入 `mw-mod-claims`、`mw-runtime`、`mw-save`，`gamepad` 引入 `gilrs` 手柄后端。
- **依赖 / 被依赖**：汇总上面所有客户端包加 `mw-ui`、`mw-items`、`mw-telemetry`、可选 `mw-machine-ui` / `mw-mod-claims` / `mw-runtime` / `mw-save`。
- **负责方**：本方。**完成度**：G0–G4 默认装配验收完成；联机界面与最小闭环已接线，桌面稳定性与加载性能持续优化。

## 联机与协议

- **mw-wire**（`crates/mw-wire`）：区块、环境快照、生物同步与增量帧（`ChunkDelta`）及线上物品名称表的编解码，校验帧与标识映射，有序接收实体更新；依赖 `mw-world`，被 `mw-network` 使用。
- **会动的结构上的位置**：玩家站在大环上时，位姿帧另带空间编号和格子坐标（`mw_wire::Aboard`），主世界坐标由服务端按模拟时间重算，环带着人走不占移动预算。服务端从存档读出大环（`authority/decks.rs`，依赖 `mw-motion`、`mw-ring`、`mw-space`、`mw-space-store`、`mw-space-walk`），在 `authority/presence/` 里核对上下环、在环上走动，以及主世界和环两边的墙。熔星炉成形时服务端按 `mw-forge-ring` 建环，控制器拆掉就收走。客户端每秒用 `MWY1` 取一次附近的环、成形的熔星炉和服务端游戏时间，附近有环时改为每 0.3 秒，没见过的环取整份方块（`Space::pack`），改过的只取变了的格子；`mw-play::spaces::remote` 照校对过的服务端时间摆放，两次校对之间自己往下算。看别人也用格子坐标加环此刻的姿态，延迟不会让人从甲板上滑开。环上挖放沿用载具的 `Deck` 命令（`exec_deck.rs`），边缘和骨架不能改；环第一次被改时它的摆放进日志，铺面重放时照规则重铺（`decks/ring_edit.rs`）。环上还不能放箱子和机器。
- **mw-session**（`crates/mw-session`）：联机会话纯状态机，按玩家去重，重连时选择差量或快照；无依赖，被 `mw-network` 与 `mw-net` 使用。
- **mw-network**（`network/`，独立工作区）：加密连接与实时权威服务端。QUIC 优先，UDP 不通时回退 TCP + TLS 1.3，两条路径共用身份与指纹验证；支持只读场景同步、一致快照读盘、过渡存档双槽选新、幂等命令闭环与在线玩家列表（#1010 / #1014–#1016）。依赖 `mw-world`、`mw-save`、`mw-runtime`、`mw-wire`、`mw-session`、`mw-mod-drops`；被 `mw-net` 使用。
- **mw-net**（`client/net`）：客户端联机会话门面。在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口、`RemoteChunkSource`、权威命令发送与断线幂等重连（#1029）。依赖 `mw-network`、`mw-session`、`mw-world`；被 `mw-desktop`、`mw-local-host` 使用。
- **mw-net-glue**（`client/glue`）：游戏层命令、方块改动、掉落和生物与会话层之间的换算。依赖 `mw-net`、`mw-network`、`mw-play`；被 `mw-desktop` 和 `mw-net` 的对照测试使用。
- **mw-local-host**（`client/host`）：单人世界的本地宿主。在本进程里开权威服务并让本机玩家连上，管存档锁、推进、自动存档、暂停和退出；状态在模拟线程上取，区块编码和提交在另一个线程上做。默认不用，`MW_LOCAL_HOST=1` 打开（#2825）。依赖 `mw-net`、`mw-network`、`mw-migrate`、`mw-save`；被 `mw-desktop` 使用。
- **整体缺口**：联机最小闭环已接线（#1021 / #1029 / #1030）；独立权威服务端的系统级验证仍在途（#1023）。

## 无窗口宿主、验证与开发工具

- **mw-headless**（`apps/mw-headless`）：无图形、无窗口的完整运行时宿主。按 `--modules`（默认固定负载电网，`line` 产线追帧，`all` 装配全部玩法）与 `--shards` 载入 27 个 `mw-mod-*` 与内容分片；支持日志回放（`--log`）、离线结算（`--offline-to` / `--offline-budget`）、世界管理子命令（#999）、本机只读年表控制台（`--console`）与目录投递（`--bridge-dir`），以及多档性能基准（`--bench module/`、`--bench industry`、`--bench scale`、`--example shared_grid`）。
- **mw-bench**（`crates/mw-bench`）：确定性回放、状态对照与性能统计框架。只依赖 `mw-core`，被 `mw-headless` 使用。
- **mw-simulator**（`apps/`）：M0 命令行回放器。`cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json` 末行应为 `PASS 9 cases, 57 checkpoints, 3 schedules`；另有 `--at` 查询与 `--bench`。
- **mw-demo**（`apps/` 与 `demo/`）：浏览器原型。同一个 `mw-machine::orders` 编成 WebAssembly，由 `demo/*.js` 渲染；`python3 -B demo/build.py` 构建。
- **mw-telemetry**（`crates/mw-telemetry`）：运行时遥测（帧时间环、分段耗时、计数器、日志环、系统与显卡参数、卡顿检测、只读探针），并新增滚动日志文件、分级过滤与脱敏崩溃报告原语（#978 / #986 / #998）；被 `mw-runtime`、`mw-desktop`、`mw-headless`、`mw-mcp` 使用。**mw-mcp**（`apps/`）把探针转成 MCP 工具，见 `docs/guides/devtools.md`。
- **mw-agent**（`client/agent`）：无窗口代理宿主，不开窗口与图形设备，复用 `mw-play`、`mw-trials`、`mw-chat` 与 `mw-telemetry` 控制扩展按固定 0.05 秒步长驱动整局游戏。支持探针常驻模式和 `--script FILE.jsonl` 回放模式；仅在 `agent.act`、`agent.wait` 与 `agent.goto` 时推进游戏时间，确保相同命令序列产生一致的工业状态与背包结果。
- **web/**：网页控制台前端，静态页面，无构建步骤；已接通 `mw-headless --console` 本机只读年表与库存查询接口（`GET /api/chronicle`、`POST /api/query`）及 `--bridge-dir` 目录投递；早期 `mock/views.json` 仍用于 `?preview=1` 静态预览。`mw-console`、`mw-console-alerts`、`mw-console-auth`、`mw-console-series`、`mw-board` 这 5 个规则包目前仍无宿主依赖。
