# 关键数据流

五条主线，都以 main 的代码为准，函数名可在对应包里直接搜到。

## 1. 启动到进入世界

```mermaid
sequenceDiagram
  participant U as 玩家
  participant D as mw-desktop
  participant P as mw-play (VoxelGame)
  participant S as mw-save
  participant G as mw-worldgen
  U->>D: 运行 mw-game
  D->>D: voxel_app::run 打开窗口，加载材质包，显示标题菜单
  U->>D: 新建世界 / 继续游戏
  D->>P: VoxelGame::open(存档目录, 种子, 配置)
  P->>P: 登记地形、基础与工厂方块、库网和窑体，再应用资源包模型
  P->>S: saving::open 有 world.txt 就读元数据，否则新建
  S-->>P: 种子、出生点、玩家位置、保底记录
  P->>G: 无存档时 new_world 搜索出生点
  P->>P: Industry::new 并读 state.* 工业状态，装配 ChunkStreamer
  P-->>D: 游戏对象
  D->>D: 每帧采样输入，调用 frame_with，结果交给渲染器
```

要点：
- 一个世界一个存档目录（用户数据目录的 `worlds/`）；`MW_SAVE_DIR`、`MW_NO_SAVE`、`MW_SEED`、`MW_PACK` 环境变量可覆盖。
- `registry_setup::build` 先调用 `mw_worldgen::Palette::register` 登记地形。`mw_machine::register_machine_blocks` 按旧顺序穿插登记沙盒建材、连接件、家具和设备。`mw_vault::register_vault_blocks` 和窑体登记完成后，资源包模型更新同名方块的形状。`mw_vault::vault_ores` 按名称查找两种矿石编号，交给 `Palette::with_rare_ores`。
- 桌面界面通过 `mw_play::default_items` 使用与工场、电网相同的[物品与配方装配顺序](content-and-packs.md)。
- 存档里缺失的方块名按空气读并打印警告，不会崩溃。

## 2. 区块流式加载

```mermaid
flowchart LR
  eye[玩家眼位] --> upd[ChunkStreamer::update]
  upd --> plan[加载规划 plan: 该加载 / 该卸载]
  plan --> gen[工作线程 生成区块 ChunkSource]
  gen --> ins[主线程放入世界]
  ins --> light[工作线程 算光照 5x5x5 快照]
  light --> mesh[工作线程 生成网格 GreedyMesher / LodMesher]
  mesh --> out[StreamUpdate: meshes + removed]
  out --> gpu[mw-graphics 按修订号上传 / 释放]
```

要点：
- `ChunkSource` 是接缝：有存档的区块由 `SavedSource` 直接读，没改过的由 `mw-worldgen` 按种子重新生成，两者对上层一样。
- 工作线程做生成、光照、网格；主线程只做放入世界与收取结果。光照结果与线程数无关。
- 按环带（`LodRing`）选细节层级，远处用粗网格，接缝由 `CoarseView` 处理。
- 卸载时，被玩家改过的区块立刻写入存档（`evicted`）。
- 已知问题：新区块批量到达时主线程有帧时间尖刺（Issue #555），在途修复是按时间预算处理。

## 3. 挖掘、放置方块

```mermaid
sequenceDiagram
  participant Pl as mw-player
  participant G as VoxelGame.step
  participant W as World (唯一写入者)
  participant I as Industry / 物流 / 库网
  participant Sv as Survival 背包
  Pl->>G: FrameOutput.mining = Break(cell) / action = Place(cell)
  G->>Sv: can_break 检查；collect_break 方块变物品
  G->>W: set_block(pos, AIR 或手持方块)
  W-->>G: drain_events 变更事件
  G->>I: conduits.on_events；apply_world_events（机器方块出现或消失）
  I-->>G: 掉落物（机器拆除还出的物品）
  G-->>Pl: 下一帧的 FrameOutput（网格增删、提示、opened）
```

要点：
- **玩家不写世界**，只输出命令；`VoxelGame` 是唯一写入者，写入后统一取走世界事件，避免队列累积。
- 机器与电力方块的“出现与消失”完全由变更事件驱动：放下方块就有机器，拆掉就还物品（`FrameOutput.drops`）。
- 创造模式不消耗也不掉落；生存模式经 `Survival` 借用背包。
- 右键机器返回 `opened`，右键库网终端返回 `opened_vault`，桌面端据此打开界面。

## 4. 机器生产与电网

```mermaid
flowchart TB
  tick[VoxelGame.step 每帧] --> ind[Industry::tick dt 秒]
  ind --> ms[累计整数毫秒 carry]
  ms --> f[Workshop.advance 与 Factory.tick_with_orders]
  f --> plant[Plant: 机器批次与进度]
  plant --> auto[完工和到货后按库存自动排单]
  auto --> grid
  f --> grid[mw-power Grid: 拓扑 分配 结算]
  f --> belts[传送带与流体管 同一个钟]
  plant -- PowerClient --> grid
  plant <-- MachineFace --> belts
  wells[wells: SourceGate 抽取设备] --> plant
```

要点：
- 浮点的帧时间只在 `Industry::tick` 的入口转成整数毫秒（带余数累计），之后全是整数。工场在每个事件时刻为有空槽、无待开工批次的机器选单，长时间推进中可以换配方。
- 机器、传送带、流体管**同一个钟**推进（Issue #108“统一 tick 驱动”仍在收尾）。
- 电网每次推进先按优先级分配，再按毫秒结算能量；设备拿不到满额电就停，停工原因可读。
- 流体田：抽取设备每 10 秒周期向 `wells` 要量，`Ledger::draw` 扣储量；储量走存档域 `fluid-fields`。
- 当前自动排单是“有料就开工”的简化版；按工艺卡预估缺料并调度的自动制作是 Issue #192。

## 5. 存档

```mermaid
flowchart LR
  save[VoxelGame::save<br/>每 30 秒 / 退出 / 卸载] --> mod[take_modified 改过的区块]
  save --> meta[元数据: 种子 出生点 玩家位置 方块名称表]
  save --> st[StateStore 按域名存状态]
  st --> a[state.machines.mws 机器]
  st --> b[state.power-blocks.mws 发电机与电池]
  st --> c[管线 标签 容器 库网盘架 流体田储量]
  mod --> rf[区域文件 8x8x8 区块 游程编码 带校验 整体换名]
```

要点：
- **只存玩家改过的区块**，其余由种子重新生成；因此“生成器版本”必须稳定，换算法等于改旧世界（`mw-oredist` 的“新世界预设”就是为此留的）。
- 方块在存档里写**名称**，读档按名称换成当前编号；名称表只增不改。
- 方块以外的状态按“域名”整体存取（带校验，换名写入，坏文件改名留存），持有者实现 `Persist`。
- 机器读档采用“先停放，方块出现时取走”：不必等区块加载。
- 版本迁移框架 `mw-migrate` 已有，但游戏打开存档的路径尚未调用它。
