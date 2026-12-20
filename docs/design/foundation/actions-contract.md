# 领域契约与 `mw-actions`：接口、首批包与 #1140 / #1198 的 PR 拆分

**第 1 版，按下列默认实施。** 负责人 2026-12-20 授权底座收尾由我方线程按默认推进，第 6 节各项先按默认实现，负责人可随时推翻。 细化 [simulation-hosts.md](simulation-hosts.md)（#1149）第 2.1、3、4 节与 [online-loop.md](online-loop.md)（#1148）第 5、6 节，承接 #1140 与 #1198 第 4–6 步。依据 `main`、`origin/feat/1135-live-world`（#1179）、#1204、#1205 的现状。下文“现状”均已核对源码，标“拟议”的才是新增。

## 1. 领域契约（拟议，放进 `mw-runtime::action`）

放置：新增 `crates/mw-runtime/src/action/`，不新增依赖。契约只含通用数据与两个特征，不认识具体玩法，各领域包本来就依赖 `mw-runtime`，不会出现域间引用。复用现有类型：`RawCmd`（`player, op, expected_revision, target, payload`）、`Receipt { revision, output }`、`CommandError::{Stale, Rejected}`、`System::command_as / preflight_command / snapshot / save`、`StateStore`、`Reader/Writer`。不复用 `Context`（只在 `tick` 内有效）。

```rust
// 作用域修订：域名 + 域内键。域整体修订就是 World::revision(系统名) / LocalWorld::revision(钩子名)。
pub struct Scope { pub domain: &'static str, pub key: ScopeKey }
#[non_exhaustive] pub enum ScopeKey { Whole, Chunk([i32;3]), Block([i32;3]), Player(u64), Entity(u64) }
pub struct Pin { pub scope: Scope, pub rev: u64 }       // 预期修订：check 时读到的值，提交时必须仍相等

// 守恒账：每行是“某物品在某处的增减”。物品 = 稳定键 + 完整附加数据（键升序），不用数值编号。
pub struct ResKey { pub item: String, pub data: Vec<(String, Vec<u8>)> }
pub enum Place { Inventory(u64), Container([i32;3]), Ground(u64 /*掉落编号，新建用 0*/), Mint(Reason), Burn(Reason) }
pub struct Ledger(pub Vec<(ResKey, Place, i64)>);
pub enum Reason { BlockDrop, ToolWear, Consume, Spawn }  // 非守恒来源，每种操作只允许白名单内的几种

pub struct Checked<P> { pub plan: P, pub reads: Vec<Pin>, pub writes: Vec<Pin>, pub ledger: Ledger }
#[non_exhaustive] pub enum Reject {                      // 一律表示“状态未变”，可封存为 NotExecuted
    Stale { scope: Scope, expected: u64, actual: u64 },  // 对应 CommandError::Stale
    OutOfReach, NoLineOfSight, WrongTool, NoSpace { key: ResKey, short: u32 },
    Denied, Missing, Conflict, Invalid(&'static str),
}

pub trait Domain {
    const ID: &'static str;       // = System::name，如 "base:terrain"
    type Intent;                  // 纯数据，由 mw-actions 按操作生成
    type Plan;                    // 纯数据，域内私有，可编码
    type View: ?Sized;            // 只读视图 trait（dyn），由域包定义，宿主实现
    type Stage: Stage;            // 暂存差量，绝对写入（“槽 3 := X”，不是“槽 3 加 2”）
    fn check(view: &Self::View, intent: &Self::Intent) -> Result<Checked<Self::Plan>, Reject>;
    // 在“视图 + 本操作已暂存差量”上叠加，后一个 apply 看得到前一个的结果。
    fn apply(view: &Self::View, stage: &mut Self::Stage, plan: &Self::Plan) -> Result<(), Reject>;
}
pub trait Stage: Default { fn is_empty(&self) -> bool; fn encode(&self) -> Vec<u8>; fn decode(b: &[u8]) -> Result<Self, String>; }
```

**语义约定。**
- `check`、`apply` 是纯函数，不扣料、不写事件、不读时钟，毫秒和随机数经 `Intent` 传入。同输入同输出，满足 1/2/4/8 线程比对。
- 每个域另导出 `pub fn commit(state: &mut X, stage: Stage, now_ms)`，**对已核对的修订不可失败**，两个宿主都只调它：服务端在系统的 `command_as` 里解码 `Stage` 后调用，单机钩子直接调用。事件放进域状态的待发队列，下个 `tick` 再 `Context::emit`（沿用 `DropsSystem::queued`）。
- 修订：每次 `commit` 使该域 `System` 修订 +1（现有 `World::submit` 行为）。细粒度修订（区块、玩家）由域自己存并随域状态编码。客户端预期修订放在请求体 `expect: Vec<Pin>`，随摘要一起防重放，`check` 对比后返回 `Reject::Stale`，映射为 `CommandError::Stale`。
- 视图 `impl` 在宿主：服务端用 `World::snapshot_of::<XSnapshot>(ID)`（`submit` 后立刻重新发布，下一条命令读到上一条结果）；单机用 `PlayState` 的借用字段。

**守恒核对（`mw-actions::merge`）。** 把各域 `Checked.ledger` 并成一张表，按 `ResKey` 求和：(1) 各 `Place` 之外的合计必须为 0；(2) `Mint/Burn` 只允许该操作白名单内的 `Reason`；(3) `Inventory/Container` 行的减少量不得超过 `view` 读到的现有量；(4) 增加量不得超过容量（由 `check` 保证，`merge` 再核）。另核对读写集：两个计划写同一 `Scope` 且不在同域则 `Conflict`；任一 `Pin` 与当前修订不符则 `Stale`。核对失败不进入 `apply`。

## 2. 首批包与依赖方向

`mw-play`、`mw-authority` → `mw-actions` → 域包 → `mw-runtime`（及各自规则库）。域包互不依赖，不依赖宿主、客户端、图形、存储。CONTRIBUTING 现有规则“接线模块不引用同层模块”须为 `mw-actions` 开编排层例外，同步改 `tools/check_structure.py` 与依赖表（见问题 1）。

| 包 | 职责 | 公开接口 | 依赖 | 备注 |
| --- | --- | --- | --- | --- |
| `mw-actions` | 操作表：每种操作的涉及域、检查顺序、应用顺序、守恒白名单、触达与视线 | `Action`、`Request { player, op, now_ms, seq, action, expect }`、`Views<'a>`、`Stages`、`run(&Views, &Request) -> Result<Outcome, Reject>`；`Outcome { stages, ledger, pins, touched, output, handoff: Option<HandoffKind> }` | `mw-runtime`、各域包、`mw-player`（射线与触达常量，#1205 后）、`mw-items` | `Stages` 是静态结构体，每域一个字段，波次增加字段，不用动态分发 |
| `mw-mod-player`（首批为背包段） | 两套背包、模式、选中格、权威位姿、个人重生点。操作：槽位点选/拖放/快速移动（复用 `mw_items::transfer` 纯函数）、`Give`、`Take`、`WearHeld`、`SwitchMode`、`BindRespawn`、`SetPose` | `PlayerRead`（`core(p) -> Option<&PlayerCore>`、`rev(p)`）、`PlayerStage`、`commit` | `mw-items`、`mw-runtime`；位姿移动校验后接 `mw-player` | 不依赖 `mw-player-store`。`PlayerCore` 与 `PlayerState` 由宿主互转。`Mode` 现有三份（`survival.rs`、`mw-player-store`、#1204 的 `PlayerHost`），建议收到 `mw-items::player`，待 #1204 合入后统一 |
| `mw-mod-terrain` | 唯一写格子：放置、移除、门两半、床；`BreakSpec`（方块名、硬度、所需工具种类与档、掉落表、容器种类） | `TerrainRead`（`block(pos)`、`chunk_rev`、`break_spec`、`solid`）、`TerrainWrite { set }`（宿主存储实现）、`TerrainStage`、`commit` | `mw-world`、`mw-sandbox`、`mw-runtime` | 自 `network/src/authority/terrain.rs`（`TerrainSystem`，`base:terrain` v1）抽出。方块↔物品对应与掉落表自 `client/play/src/survival.rs` 的 `RENAMED` 等移入 `mw-sandbox` |
| `mw-mod-containers`（首批：箱子与遗物箱） | 槽位、可放量、清空、转移；熔炉段（四槽加燃烧状态，`furnaces` v2 编码） | `ContainersRead`（`chest(pos)`、`rev(pos)`）、`ContainersStage`、`commit` | `mw-items`、`mw-runtime` | 自 `client/play/src/chests*.rs`、`container_codec.rs` 抽出，保留 `chests` v3 编码。容器是否存在由 `BreakSpec.container` 经 `mw-actions` 传入，不读地形 |
| `mw-mod-drops`（改动） | 地面物品唯一集合 | 新 `DropsRead`（`near(pos, r)`、`get(id)`、`rev`）、`Intent::{Spawn, Take{id, max}}`、`DropsStage` | 增加 `mw-items`（存稳定键与数据） | 见下 |

**`mw-mod-drops` 改动。** (1) 内部 `FlatField` 换成宿主给的 `Field`（地形、流速），堆叠上限取 `ItemRegistry`。(2) 文本命令 `spawn/scatter/collect`（`commands.rs`）改为结构化 `Intent`，旧文本入口保留到单机切换完成再删。(3) 拾取按掉落编号 `Take{id, max}`，不再按坐标半径吞食，同刻两人抢同一堆由请求顺序决定。(4) `ItemDrop` 增加不透明数据号，状态域升 `base:drops` v2，按稳定键加完整数据编码，数据不同不合并。(5) `DropCollected` 事件保留。

**后续波次**（均在 #1198 内，各自实现同一 `Domain`）：`mw-mod-vitals`（等 #1205，`mw-vitals` 已进 `crates/`）→ `mw-mod-diet`（现有 `PlayerDiet` 加 `check/apply` 薄层）→ `mw-mod-physics`（要求第 5 节整数步长）→ `mw-mod-actors`、`mw-mod-environment`（跳夜）→ `mw-mod-containers` 熔炉段（已接入，见 D1 补注）。`mw-mod-player` 的移动段在 `mw-player` 就位后接入。

**`mw-actions` 首批操作。** 每个操作固定“检查顺序 → 应用顺序”，后续波次只加字段与操作：

| 操作 | 检查顺序 | 守恒白名单 | 回执类别 |
| --- | --- | --- | --- |
| `Break{pos}` | player（读手持、权威位姿）→ 触达/视线 → terrain（`break_spec`、档位）→ [containers 清空→ 背包放得下全部，带数据栈放不下则拒] | `BlockDrop`、`ToolWear` | 容器为空时 `Applied`，否则 `Durable` |
| `UseBlock{pos,face}` | player（手持方块，扣 1）→ 触达/视线 → terrain（放置） | `Consume` | `Applied` |
| `Pickup{drop_id}` | player（权威位置距掉落 ≤ `pickup` 触达，拟议 2.5 m）→ drops（余量）→ player（容量） | 无 | `Durable` |
| `Inv{op}` | player | 无 | 只改玩家分片，`Applied` |
| `Container{pos,op}` | 触达 → containers → player | 无 | `Durable` |

顺序固定为“域名字典序申请 `Pin`，按操作表应用”，不由宿主决定。`Door`、`Sleep`、`Die` 在 #1198 加入，规则见 simulation-hosts.md 第 3 节表。

## 3. 两种宿主的适配

**单机（`mw-play`）。** 现状：`LocalWorld<PlayState>` 的 `Hook(id, Stage, fn)` 在 `advance` 内按声明顺序调用，`LocalState::command` 没有帧借用，不能直接做跨域操作。拟议：
1. 界面输入进入 `Frame.requests: Vec<Request>`（到达序即队列序，毫秒取 `Interval.to`）。
2. 新钩子 `Hook("actions", Stage::Commands, step)` 先于所有 `Sim` 钩子运行：逐条取请求，从 `(&mut PlayState, &mut Frame)` 构造 `Views`，调 `mw_actions::run`，通过则按固定域序调各域 `commit`，结果写进 `Frame.results`，同一步内完成，即提交点。
3. 无回执账本（本地无重放），但保留 `op` 递增用于回放比对。存档仍走 #1075 同代提交，玩家随 `host-player` 状态域（#1204）。
4. `survival.rs`、`dropped.rs`、`chests_api.rs` 的直接写路径在 PR 中逐个改为发 `Request`，旧路径随之删除。`PlayerHost`（#1204）持有的两套背包就是 `PlayerCore` 的存放处，`mw-mod-player` 的 `commit` 直接写它。

**服务端（`mw-authority`，现 `network/src/authority`）。** 现状：`exec.rs::execute_command` 做授权、`SessionServer::submit` 幂等准入（`Admit::New/Replay/InFlight/Stale`）、只认 `PlaceBlock`、`World::submit(RawCmd{target:TERRAIN_ID,..})`、`sessions.commit`。拟议顺序（均在模拟线程，同一游戏毫秒内无交错）：
1. 授权与准入不变，`Admit::New` 才继续。命令体解码成 `Request`，到达序号 `seq` 取自队列（`queue.rs`）。
2. `Views` 从 `World::snapshot_of` 取，位姿取自 B4 的 `presence`，`mw-mod-player` 接管位姿前由适配层实现 `PlayerRead::pose`。
3. `mw_actions::run`。`Err(Reject)`：`sessions.commit(.., NOT_EXECUTED)`（`recovery.rs` 现有封存），回 `Rejected`，不写日志。
4. `Ok(outcome)`：**先**把 `outcome` 追加到交接日志（第 4 节），B6 类先落盘；**再**调 `World::submit_group`（拟议，见下）一次提交；**再** `sessions.commit(player, op, ActionOutput)`；最后标脏区块、玩家，按回执类别回复。
5. 周期存档（`boundary.rs::save_boundary`，30 s）：同一边界取脏玩家 → `LocalPlayers::open` + `stage(基准代, 脏玩家)` → 世界批次内写 `authority-players` 与 `authority-journal` 域 → `ChunkStore::flush`。

**`World::submit_group`（拟议，`mw-runtime`）。** `submit_group(GroupCmd { player, op, parts: Vec<Part{target, expected_revision, payload}> }) -> Result<Vec<Receipt>, CommandError>`：账本只记一条（目标 `"group"`，载荷为各部分摘要串联）；先核对全部修订与跨系统守卫，再对每部分调现有 `preflight_command`，再按序 `command_as`，各系统 +1 修订并重发快照。第一部分之后出现失败说明域违反“commit 不可失败”，世界置毒并拒绝后续提交，宿主停服，从上一完整代恢复。它不复制状态，也不引入新的联合回调。

## 4. #1140：命令、校验、玩家分片与交接日志

**新命令。** 扩展 `AuthorityCommand`（现仅 tag 1 `PlaceBlock`，`MWC1` 头，上限 4096 字节）：

| tag | 载荷（小端） | 说明 |
| --- | --- | --- |
| 2 `Break` | `pos 3×i32, face u8, expect_chunk_rev u64` | 工具取权威手持，不收客户端槽号 |
| 3 `Use` | `pos 3×i32, face u8, hand u8, expect_chunk_rev u64` | 放置手持方块、开门、开箱（开箱只读，回容器内容） |
| 4 `Pickup` | `drop_id u64, expect_drop_rev u64` | |
| 5 `Inv` | `kind u8, slot u16, slot2 u16, button u8, expect_inv_rev u64` | 点选、拖放、快速移动、选中格 |
| 6 `Container` | `pos 3×i32, kind u8, slot u16, count u32, expect_rev u64` | 箱包互转 |

tag 1 在 `Use` 落地的同一 PR 删除（`mw/3` 尚未发布，无兼容负担）。位姿不由客户端上送，服务端用权威位姿。`MAX_CMD_LEN` 不变。

**校验。** 全在 `mw-actions`：(1) 触达：权威眼位到目标方块中心 ≤ `mw_player::config.reach`（现 5.0 m）；(2) 视线：从眼位到目标沿 `mw_player::raycast` 走 `TerrainRead`，首个命中必须是目标格（放置则是其相邻格），复用 B4 的位置校验，不新写射线；(3) 工具：`BreakSpec.tool/min_tier` 对 `ItemDef.tool`（`ToolSpec{kind, tier, ..}`），不够则 `WrongTool`；(4) 库存：手持、扣料、容量全以服务端 `PlayerCore` 为准，客户端背包只做显示；(5) 授权：区块可编辑权（`grants.can_edit`）不变，在 `Break/Use` 之前判。

**玩家分片。** 首次入场 `PlayerStore::load`，无则以世界出生点新建，转成 `PlayerCore` 放进 `mw-mod-player` 状态，之后只改这份，改动令 `revision += 1` 并记入脏集。30 s 存档与正常退出走 `LocalPlayers::stage`（见 `crates/mw-player-store/src/lib.rs` 的 `PlayerState`、`PlayerStore`），格式不改。生命、氧气、饮食在 `mw-mod-vitals`、`mw-mod-diet` 接管前仍由分片的 `health, air_ms, diet` 字段原样搬运。`mw-player-store` 的备份缺口（`players/` 未随 `backup.rs` 复制）在启用前单独修。

**交接日志 `mw-journal`（拟议新包，仅 `std` 与 `mw-save`）。** 一条按序追加的重做日志：**所有**成功的操作都写一条，普通操作不等落盘，`Durable` 类写完调 `fsync`，同一文件内更早的记录随之落盘。这样“挖后即拾”的前置（方块移除、掉落、工具磨损）天然被保护，不需要另列依赖。

- 位置：`<世界目录>/journal/j-<首序号:016x>.mwj`，分段上限 8 MiB。
- 段头：`"MWJ1"`、`u32 版本=1`、`u64 实例号`。
- 记录：`u32 体长`、`u32 crc32(体)`、体。体长上限 64 KiB，超限的结果在 `run` 阶段拒绝（`Invalid`）。
- 体：`u8 种类`（1 `Applied`、2 `Sealed` 封存的未执行、3 `Fault`）、`u64 seq`（实例内单调，即交接号）、`u64 player`、`u64 op`、`u64 now_ms`、`u8 handoff`（0 无、1 拾取、2 拆箱、3 箱包互转、4 遗物）、`u32 摘要数 + (域名 str, u64 提交前修订)`、`u32 域数 + (域名 str, u64 提交后修订, bytes Stage)`、`bytes 回执输出`。`Sealed` 只有头字段加请求摘要。
- 存档配合：世界批次内新增域 `authority-journal` v1：`u64 实例号, u64 next_seq, u64 applied_upto`。`applied_upto` 是该世代已包含的最大 `seq`；玩家分片与世界同批次提交，所以一条记录对一个世代要么全含要么全不含。

**两方对账与交接号。** 源侧扣除与目标侧入账在同一条 `Applied` 记录里，各域 `Stage` 都是绝对写入，交接号即 `(实例号, seq)`。目标幂等：回放时某域当前修订不等于记录里的提交前修订，则说明已含此记录或被篡改，按下条处理。

**恢复（拟议顺序）。** (1) 选完整世界代 G 及其配套 `authority-players`；(2) 读 `authority-journal`；(3) 顺序扫描日志，丢弃序号 ≤ `applied_upto`，校验 crc，只允许末尾记录被截断；中间坏记录则停用相关写入并保留现场；(4) 对每条记录：所有域的当前修订等于记录的“提交前修订”则调各域 `commit` 并把 `output` 放回 `OpTable`（原号重试得到原结果）；已含则跳过；既不等于提交前也不等于提交后则停止，报告首个分歧；(5) 完成后才开放入场。`Sealed` 重建封存，使补货后的旧请求仍被拒。回收：段内最大 `seq` ≤ 所有仍可恢复世代的 `applied_upto` 最小值，且不在备份保护范围内，才可删除；首版只写不删。

**已接线（C3，`network/src/authority/handoff*.rs`）。** 日志在世界目录 `journal/`，实例号存 `journal/instance`。所有写玩家域或世界域的入口都先写日志再提交：背包命令、放置、挖掘、使用、拾取，以及服务端 `/give`、`/setblock`；入口只挂 `log_parts`（先落日志，失败则不提交）、`seal_not_executed`（先写 `Sealed` 再封存回执）、`void_logged`（日志已写而世界提交失败，写 `Fault` 作废该序号）。记录 `output` 前 9 字节是账本标记（玩家命令或服务端命令）与请求摘要，其后是**提交前就已确定**的回执字节（世界修订加一、放置计数加行数），所以重放后原号重试得到崩溃前的同一回执；提交后若与日志里的回执不符，调试构建断言失败。世界域的暂存字节前 16 字节是世界写者与世界操作号，重放用同一写者，世界账本的去重记录与崩溃前一致。玩家域修订取“分片修订 + 本进程增量”，跨重启稳定。存档边界在同一批次写 `authority-journal` 域（实例号、`next_seq`、`applied_upto`）。启动在开放入场前重放，并刷新发布缓存：`mw-session` 新增 `Server::replay_commit`，已知操作号保持原样，重放两次无害；任一域修订既非提交前也非提交后，或域未挂载，服务拒绝启动并保留现场。拾取（`Handoff::Pickup`）写完 `sync`。换维（`authority:player-dimension`）与新玩家入场（`authority:player-admit`，带出生点）也走同一套记录。未接：容器域（宿主还没有容器状态，挂载后按域名走同一条重放路径）。

**验收对照。** 超距、穿墙、工具与库存不符：`Reject`，状态不变。掉落只一次：`Break` 的 `BlockDrop` 铸入一次，重发走回执。两人抢拾：`Take{id}` 后一请求读到更新后的余量。总量守恒：期初 + 合法产出 − 合法消耗 = 背包 + 容器 + 地面，由 `merge` 逐条与日志重放后的全局核账共同保证。

## 5. PR 拆分与顺序

编号为建议。“冲突”列只写与 #1179、#1204、#1205 的文件重叠。

| PR | 内容与主要文件 | 前置 | 并行组 | 冲突 |
| --- | --- | --- | --- | --- |
| A1 | `mw-runtime::action` 契约类型、`Domain/Stage`、`World::submit_group`、测试：`crates/mw-runtime/src/action/*`、`world/group.rs`、`lib.rs` | 本设计 | 甲 | 无 |
| A2 | `mw-journal` 新包（读写、crc、截断、分段、回收接口），含崩溃注入测试 | 本设计 | 甲 | 无 |
| A3 | `mw-actions` 骨架：`merge`（守恒、读写集、Pin）、操作表、触达与视线、用假域测试：`crates/mw-actions/`、`tools/check_structure.py`、CONTRIBUTING 依赖表 | A1，#1205（射线） | 乙 | #1205 改 CONTRIBUTING、`check_structure.py`，合入后再 rebase |
| B1 | `mw-mod-player` 背包段：`PlayerCore`、`Inv` 操作、`Give/Take/WearHeld`、`PlayerRead/Stage/commit`，`Mode` 统一 | A1 | 乙 | `Mode` 统一等 #1204 合入 |
| B2 | `mw-mod-terrain`：先**复制**抽出 `TerrainSystem`，加 `TerrainRead/Write/BreakSpec`；`mw-sandbox` 增方块↔物品与掉落表 | A1 | 乙 | #1179 大改 `network/src/authority/terrain.rs`，**删除旧文件放到 C1 里，#1179 合入后做** |
| B3 | `mw-mod-containers`：先**复制**抽出箱子与遗物箱，`chests` v3 编码保持 | A1 | 乙 | #1204 动 `client/play/src/{game,saving,lib,remote}.rs`；本 PR 只新增 crate，不碰 `client/play` |
| B4 | `mw-mod-drops` v2：结构化 `Intent`、`Field` 由宿主给、稳定键与数据、`Take{id}`：`crates/mw-mod-drops/`、`crates/mw-drops/` | A1 | 乙 | #1179 在 `network/.../state.rs` 装配掉落，只改包内文件，装配改动归 C1 |
| C1 | 服务端接线：命令 tag 2–6、`execute_command` 改走 `mw_actions::run` + `submit_group`、`Views` 适配、删旧 `TerrainSystem`、客户端 `net` 的命令编码：`network/src/authority/{command,exec,state,terrain}.rs`、`client/net/src/worker/*` | #1179 合入，A1–A3、B1–B4 | 丙 | **与 #1179 同文件**，必须在其后 |
| C2 | 玩家分片接线：入场 `load`、脏集、`boundary.rs` 存档加 `stage`，`mw-mod-player` 状态 | C1，B1 | 丙 | #1179 的 `boundary.rs` |
| C3 | 日志接线：`Applied` 追加、`Durable` fsync、`authority-journal` 域、重启恢复、`Sealed` | C1，A2 | 丙 | 同上 |
| C4 | 远端客户端：删去本地扣物、补物、捡物、背包自管，改发命令、按回执核账：`client/play/src/remote.rs`、`client/desktop/...` | C1–C3 | 丙 | #1179、#1204 都改 `remote.rs`，须在两者之后 |
| D1 | 单机接线：`Hook("actions")`、`Frame.requests`，`survival.rs`、`dropped.rs`、`chests_api.rs` 改发请求并切到新域包，删旧写路径 | #1204 合入，A3、B1–B4 | 丁 | #1204 改 `game.rs, saving.rs, remote.rs`，须在其后 |
| D2 | 双宿主回放对照：同一请求日志经 D1 与 C1 两种入口，比较 1/2/4/8 线程与中途存读档，注入崩溃与失败 | C3，D1 | 丁 | 无 |
| E1…E5 | #1198 第 4–6 步：每个 PR 切一个域的写者（vitals → diet → physics → actors/environment → containers 熔炉），每个在副本迁移、经 #1075 在新一代切换，保留回退；最后一个 PR 合并 `client/play/src/packs` 与 `crates/mw-mod-*` 重复接线 | D2，#1205 | 戊 | 各自动 `client/play` 对应文件，互不重叠 |

并行：甲组（A1、A2）与 #1179、#1204、#1205 无重叠，可立即开。乙组在 A1 后并行，且都只“新增”不“删除”，所以不与进行中的 PR 冲突。丙组全部排在 #1179 之后，丁组排在 #1204 之后。每个 PR 附：`python3 -B tools/check_structure.py`、`cargo test` 与双宿主回放结果。

## 6. 已按默认处理的取舍

1. **契约放哪、编排层怎么划。** 采用：契约放 `mw-runtime::action`（不新增依赖，运行内核仍不认识玩法），新增 `World::submit_group`；CONTRIBUTING 与 `check_structure.py` 为 `mw-actions` 单开“编排层”，允许它依赖 `mw-mod-*` 域包，其余接线包之间仍禁止互引。备选是独立 `mw-action-kit` 小包，代价是多一层依赖表。
2. **日志范围。** 采用：所有成功操作都进同一条顺序日志，普通操作不 fsync，只有拾取、箱包互转、遗物、拆箱 fsync。这比 online-loop 第 6 节“只有跨分片交接须落盘”写得多，换来前置修改自动受保护，崩溃后普通编辑可能多保留一部分（仍是一致的前缀）。备选是只记 B6 与其依赖闭包，实现更复杂。
3. **#1140 范围。** 采用：背包槽位操作（点选、拖放、快速移动）进首批，合成和熔炉放第二波，测试用创造模式与 `/give`。否则远端生存模式暂时不可玩，但可验收超距、抢拾、守恒。
4. **挖掘速度校验。** 采用：只做触达、视线、工具档位与每玩家请求限频（沿用 `mw-session` 的 `RateKind`），不记录挖掘起点和耗时。服务端校验耗时留待实测后再定。

## 7. D1 落地补注（单机接线）

单机挖掘、放置、拾取、背包点选与箱子转移已改走 `mw_actions::run_base` 与各域 `commit`，入口在 `client/play/src/actions/`，请求由 `Frame.requests` 带入，在 `Stage::Commands` 的 `base:actions` 钩子里按到达顺序执行。与 §3、§5 的偏差如下。

- **视图用快照，不借用。** 域 `View` 是 `'static`，借不到 `PlayState`。单机按请求临时构造以眼位为中心的 15 格方窗地形快照、临时玩家状态与临时箱子，提交后再写回原有的箱子库、掉落系统与 `PlayerHost`。存档格式不变（箱子 v3、掉落 v1/v2、`player.json` v1），由测试核对。
- **视线以玩家自己的射线为准。** 基座 `check_sight` 向方块中心取射线，会误拒远处平地上的合法命中。单机用 `Aim` 合成视图，只让目标格（放置时为背靠格）可见。基座侧建议改为沿命中点判定。
- **创造与副手已接入（#1198 D1 续）。** 创造模式挖放与副手放置现在也走 `Break`/`UseBlock`：创造模式不查工具档位、不磨损、不掉落、放置不扣料（容器内物品仍转入背包）；`UseBlock.hand` 取 0 主手、1 副手，副手扣料用玩家域新增的 `Op::TakeOff`。
- **熔炉已接入（#1198 E5 首段）。** 熔炉借进容器域同箱子一样：四槽加燃烧状态装成带 `Burn` 的容器，放入与取出走 `Container`，拆除走 `Break`（槽内物品转入背包，放不下回退旧路径）。输出槽只出不进，燃料槽只收燃料；燃烧的推进仍在宿主模拟步里。存档仍是 `furnaces` v2，字节由测试核对。熔炉窗口尚未改发请求。
- **光标点选箱格（窗口用）。** `Container.kind` 增加 2 左键点选、3 右键点选、4 从光标放下 `count` 件，规则与界面的 `click_left/click_right` 一致；容器域新增 `Intent::Swap`（核对原内容再写新内容），玩家域新增 `Op::SetCursor`，两侧账行按差额记、互相对冲。窗口层把 `SlotPanel` 事件翻成这些请求，见后续 PR。
- **整格移进箱子（窗口用）。** `Container.kind` 增加 5：`slot` 是主背包格序号，`count` 是界面看到的件数上限；实际件数取该格现有数、`count` 与箱子放得下的最小值，放不下的留在原格，一件都放不下则拒绝。容器域用 `Intent::Put`（先补同种未满格再填空格，与背包移动规则一致），玩家域新增 `Op::TakeSlot`，扣的正是被点的那一格。熔炉窗口不翻译这个操作。
- **副手格与收纳包格点选（窗口用）。** `Inv.kind` 增加 4：`slot2` 选区（0 副手、1 收纳包），`slot` 是区内格号，`button` 0 左键、1 右键、2 整堆移进主背包；规则与界面一致（收纳包不收扩容部件，不收的格子只许取出或补满），账为空。
- **整理与锁定（窗口用）。** `Inv.kind` 增加 5 整理主背包（快捷栏与锁定格不动，与界面的 `sort_main` 同一函数）、6 切换主背包第 `slot` 格的锁定；账为空。玩家域差量新增每模式的锁定格表（绝对写入，升序无重复），编码在每个玩家写入集合末尾追加一段，旧版差量字节读不了，只影响尚未提交的暂存。
- **状态族变体放置。** `UseBlock` 增加 `look` 一字节：放置环境编码（水平朝向、垂直视线、点击高度的十五分之几，见 `mw_world::Placement::to_code`），命中面仍由 `face` 给出；`LOOK_NONE`（0xFF）表示按手持方块原样放。地形视图新增 `placed_variant`（默认原样返回），单机宿主按状态表选出台阶、半砖、火把的变体；编码或面不合法拒绝。界面选变体前先把环境量化到同一精度，所以预测与权威结果一致。线协议的 `Use` 命令暂未带 `look`，服务端收到的都按 `LOOK_NONE` 处理，等联机线程补上。
- **丢出（Q 键与拖到窗口外）。** 新增 `Action::Throw { from, count, aim }`，操作种类 `Throw`：`from` 0 是手持格、1 是光标上的堆，`count` 至少 1，`aim` 是水平角与俯仰角各 16 位（`encode_aim`）。玩家域减少对应件数（手持格用 `Op::TakeSlot`，光标用 `SetCursor`），掉落域在眼前 0.4 米、低 0.2 米处生成一堆，初速 5 米每秒加向上 1.5，拾取冷却 1.6 秒；速度与出手位置由本层定，客户端只能给方向。生存模式的账是搬运，两侧行直接对冲；创造模式手持格不扣料，多出来的一份记为 `Spawn`，所以操作表对 `Throw` 放行 `Spawn`。线协议暂无对应命令，联机仍走原来的客户端直接丢。回执种类字节 6，附件数。
- **创造物品栏取物。** 新增 `Action::Palette { item, button }`，操作种类 `Palette`：`item` 是物品表序号，`button` 0 左键（光标空取满一组，不空清掉）、1 右键（同种加一件，否则换成一件）、2 整组放进背包（放不下的不放）、3 垃圾格（清光标）、4 中键取满。只有创造模式能用，玩家域 `Op::Palette` 拒绝其他模式；物品凭空来去，账记 `Mint(Spawn)` 与 `Burn(Consume)`，操作表对 `Palette` 放行这两项。窗口层把创造页的点击记成 `KIND_PALETTE`，快捷栏格点击记成普通点选；创造页也算窗口，预测同样先撤销再由动作重做。线协议暂无对应命令。回执种类字节 7。
- **仍走直写的路径。** 状态族变体（台阶、半砖、壁挂火把）放置、无需工具档位的方块、被模组包 `dispatch_break_block` 接管的挖掘、背包已满时的挖掘（回退到旧路径，方块照常破碎，掉落留在地上）、`throw_held`、`drop_item`、机器溢出，以及 `client/desktop` 里箱子与背包窗口对副本的直接编辑。
- **语义差异。** 基座挖掘遇到工具不符会拒绝（旧路径是破碎但不掉落），掉落直接入包，箱内物品整体转入背包；拾取为整堆或拒绝（旧路径可部分拾取）。磁吸仅牵引，实际拾取走 `Pickup` 请求。
- **已知缺口。** 基座的创造模式挖掘仍会掉落并磨损工具。门与植物上半格的边缘情形仍走旧路径。

## 8. 生命与世界类操作的单机接线补注（#1198）

单机的开门、睡觉、死亡遗物、进食、受伤与体征饮食推进已改走 `mw_actions::life::run_life` 与 `commit_life`，代码在 `client/play/src/life_run/`。体征 `VitalsState` 与饮食 `Diets` 是本机玩家这两类状态唯一的写者，`mw-vitals` 的 `Vitals` 与 `PlayerDiet` 不再被宿主直接改写。与第 3 节、第 7 节的偏差如下。

- **不挂钩子，在帧步里同步执行。** 生命状态属于玩家而不属于某个维度，不能放进每维度一份的 `PlayState`，所以不走 `Stage::Commands` 钩子，而由 `VoxelGame` 的帧步同步调用。仍是“核对、提交、同一步内完成”，视图沿用 `actions` 的做法：请求前取一份以玩家为中心的地形窗口、临时玩家状态与遗物箱，提交后写回世界、箱子、背包与重生点。
- **存档不变。** 体征仍是 `"生命 氧气毫秒"` 两列文本，饮食仍是 `PlayerDiet` 文本，随 #1204 的 `host-player` 记录同代保存，旧 `vitals.txt`、`diet.txt` 的一次性导入与备份不动，字节与旧版相同。域里更细的字段（计时器、死亡序号、遗物标记）不入文本，读档后回到初值，与旧版读档只还原生命和氧气一致。读档与改强度是宿主的整体替换（`VitalsState::insert`、`Diets::insert`），不走操作表。
- **直接调域的操作。** `run_life` 没有覆盖的重生（`Op::Respawn`，同时饮食 `Op::Refill`）、回复（`Op::Heal`）、创造免伤标记（`Op::SetCreative`）由宿主直接走体征域和饮食域的 `check`、`apply`、`commit`。命令致死、战斗伤害、摔落、熔岩、溺水、窒息、虚空都走 `Damage` 或 `Tick`。
- **推进改为固定步长。** 体征域把毫秒切成 50 ms 一步并保留余数，同样的游戏时间在 30、60、144 帧下结果一致（旧版按每帧毫秒直接累加）。饮食的衰减并入同一次 `Tick`，在玩家移动之后推进，旧版在移动之前；进食进度与疾跑限制仍在移动之前判定。
- **进食扣料按物品键。** 玩家域从背包后部往前扣同种一件，不一定是手持那一格；总数与旧版相同。吃完才一次性扣料并加饱腹，核对不过就都不动。
- **遗物只放一个箱，溢出留在身上。** 旧版放不下会接着放第二个、第三个箱；`Die` 只放一个，箱子格数取该箱方块的格数（铁箱 54、普通箱 27），放不下的留在背包，一件不丢，账为“背包 −、容器 +”。主背包与收纳包里的物品会搬，背部槽的包、升级槽与副手留在身上（旧版一并搬走）。掉出世界的死亡仍在世界出生点放箱。脚下区块未加载时不放箱，也不标记，等区块加载后补办；核对不过时标记为已办，物品留在身上。每个死亡序号只办一次，由体征记录里的遗物标记保证，重复请求为空操作。
- **睡觉的两段请求。** 单人即“全员入睡”，先以 `all_asleep` 为真请求，成功则绑定重生点并跳到日出。白天或天气不允许时整条被拒，宿主改以 `all_asleep` 为假再请求一次，只绑定重生点，提示沿用“已绑定”。环境状态每次睡觉临时由会话环境构造，提交后写回，天气推进路径不动。
- **开门走触达与视线。** 门的上下两半在一次请求里切换；触达以眼位到格心 5 米为界，比旧版按射线命中判定略严，边缘处可能点不开。
- **仍走直接写入的路径。** `try_sleep_to_dawn`（命令与测试用的公开入口）、`bind_bed_respawn` 与 `set_respawn`（重生点的直接设置）、`toggle_door` 与 `place_door`（针对 `World` 的纯函数，测试与放置用）、`/diet` 改强度与读档（见上），以及远程局的体征，均未经 `run_life`。
- **升级槽与背部槽（窗口用）。** `slot2` 选区增加 2（升级槽）、3（背部槽），点选规则与界面一致；Shift 点击背包格里的扩容部件（`Inv.kind` 2）先尝试装上。装卸会改主背包与收纳包的格数：缩小后放不下的物品先找空位，仍放不下就整个操作作废（`Invalid`），状态与堆叠倍数原样不动，账为空，不产生溢出物。增容核改的全局堆叠倍数由宿主在写回背包后对齐。玩家域差量回放时先落升级槽与背部槽、再让格数跟上，最后写主背包与收纳包，所以差量不用带格数。
- **合成格状态与点选（窗口用，设计见 [crafting-grid.md](crafting-grid.md)）。** `PlayerInv.grid` 固定 9 格；`Inv.kind 4` 的 `slot2` 增加 4（合成格），规则同副手格；`Inv.kind 7` 把格内物品退回背包，放不下的留在格里，账为空。差量区域编号增加 5。玩家文件有可选 `grid` 字段，二进制编码暂不带。
- **合成格取成品（窗口用）。** `Action::Craft{dim, mode}`（`OpKind::Craft`，白名单 `Spawn`、`Consume`）：`dim` 2 或 3，`mode` 0 做一份放到光标、1 反复做直到背包放不下（最多 64 次）；按 `Grid::find` 匹配，原料每份记 `Burn(Consume)`、成品记 `Mint(Spawn)`；没有匹配、光标放不下、参数无效一律拒绝且不留痕。配方表由宿主经 `PlayersState::set_recipes` 注入（`PlayerRead::recipes`），不设置就合不出东西；`load_state` 之后宿主要重新设置。守恒核对的背包现有量把合成格算进去。回执第 8 号（`dim`、`mode`）。界面不再自带合成格，格内容就是玩家状态里的 `grid`（格号行宽 3，随身 2×2 用 0、1、3、4），窗口翻译层把格点选、成品点击分别翻成 `Inv.kind 4`（`slot2 = 4`）与 `Craft`；联机已有线命令（`MWC1` 标签 13 `Craft`、14 `GridClear`、15 `Throw`、16 `Palette`，`Use` 末尾可选一个放置环境字节，不带环境时与旧编码逐字节相同；服务端 `exec_craft`，客户端 `SessionCmd`），窗口翻译层的 `translate_each` 暂不发它们，桌面接入后再放开。丢出在实时服上改写成掉落域的 `spawn` 文本命令，要求世界有显式物品表（`items.names`）且包含被丢的物品。
- **关窗退回（窗口用）。** 关背包窗口时界面记一条 `KIND_GRID_CLEAR`（窗口已关也取得到），翻成 `Inv.kind 7`：合成格和光标上的物品退回背包，放不下的留在原处，账为空。单机里这一帧界面算出的“放不下就丢出”的 `Drop` 一律压下，物品留在格里，下次开窗还在；联机仍跳过合成格。
- **拖放到不连续格（窗口用）。** `Inv.kind 8`（`Place`）：从光标向一格放下 `button` 件（1 到 255），`slot2` 选区（同 `kind 4`，另加 5 主背包），`slot` 是区内格号；格子必须是空的或同种且放得下、光标上要有足够件数，否则拒绝且不留痕，升级槽与背部槽照常走容量核对；账为空。界面里拖放分到不连续格时每格记一条，件数超过 255 的整批仍走直接路径。
- **放进可替换的方块（草丛之类）。** 地形域视图新增 `replaceable(pos)`（默认假；宿主认非空气、非实心、非流体的方块），放置核对改为“实心且不可替换才算被占用”，门的各半格仍不可替换。视线核对遇到可替换的目标格按 `Sight::Block`（射线首个命中就是目标格）。单机里点在草丛上放方块时，请求的点击格取草丛背面的邻格，`pos + face` 恰好是草丛所在格，不再走直接写。
- **挖掘的两种特殊模式（单机宿主用）。** `Break.face` 除 0 到 5 的命中面外取 6 或 7，其余拒绝。6（`BREAK_NO_DROP`）只拆除：不核对采集工具、不产出掉落，给玩法包接管掉落或工具不合格的方块用。7（`BREAK_TO_GROUND`）掉落直接落在地上，按 `BlockDrop` 铸造，背包满了也不拒绝，只在非创造且掉落单一时生效。宿主先发 0；背包放不下（`NoSpace`）时再发 7，其余拒绝才回退直接路径。
- **挖掘被拒的处理（单机宿主用）。** 带玩家的挖掘不再回退到直接写世界：触达、视线、修订过期按未执行处理；`WrongTool` 说明宿主与动作域对采集门槛判断不一致，以域为准，改发 6 只拆除；掉落落地后仍 `NoSpace` 是容器里带数据的栈放不下，方块不动并提示先取出；`Missing`、`Denied`、`Invalid` 状态未变。目标格没有方块时不发请求。只有没有玩家的宿主仍直接写。
