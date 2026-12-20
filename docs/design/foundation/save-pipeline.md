# 存档管线设计：代号与清单、脏域、后台写盘、合并 fsync

> 状态：第 11 节 11 项全部按维护者 2026-12-19 的答复定稿（#1–#9 按推荐；#10 状态类并入清单、`map.bin` 独立；#11 选 A，只钉住开档时的 N-1）；待合并。第 1 步，纯设计，不改任何代码与存档格式。对应 Issue #1075，来自 #1068 第 5 条；基于 `2c80daf` 主干源码核验修订。
> 约束：遵循[决策 0006](../../decisions/0006-foundation.md)、[决策 0007](../../decisions/0007-platform-and-dlc.md)；与[存档升级设计](save-upgrade-and-worldgen-versions.md)、[世界管理与恢复](world-management-and-recovery.md)衔接。底座只依赖 `mw-save`、`mw-migrate`（`mw-save` 仅依赖 `mw-world`）。

## 1. 现状与问题（按文件 + 函数名）

| 位置 | 现状 | 问题 |
| --- | --- | --- |
| `client/play/src/game_step.rs` 自动存档 | 每 30 秒在主线程调用 `Saving::save` | 序列化全部系统和区块，主线程被阻塞 |
| `mw-save::DirStore::write_state`、`write_atomic` | 每个域各写临时文件、`sync_all`、改名 | 一次存档 15–80 多次 fsync，每个文件各自“原子”，整体不原子 |
| `mw-runtime::persist::save_world` | 域用 `_alt` 双槽位，`runtime-meta` 最后写；停用模块/休眠包写入 `kept_domains` 但不重写旧文件 | 只保证运行时各域之间一致，保证不了和区域文件、`world.txt` 一致；新格式若不继承旧条目会丢 `kept_domains` |
| `Saving::evicted`（每帧） | 有改动的区块被卸载，主线程同步 `flush()` | 一次卸载就整份重写区域文件并 fsync |
| `DirStore::flush` | 先写 `world.txt`，再整份重编码每个脏区域（最多 512 区块） | 改 1 格写一整个区域文件 |
| `SavedSource` | 全局 `Mutex<DirStore>`，读写共用 | 写盘期间流式线程的 `generate` 读区块被挡住 |
| `client/desktop/src/overlay/home.rs`（`claims` 特性） | 运行中不持 `SaveLock` 另开第二个 `DirStore::open` 写盘 | 会与主会话竞争存档代号并写坏清单 |
| `client/desktop/src/voxel_app/flow.rs`、`storage.rs`、`overlay/persist.rs` | 绕过 `DirStore` 在存档目录直接写 `player.json`（主线程同步 `sync_all`）、`map.bin`、`waypoints.txt`、`vitals.txt`、`diet.txt`、`cheats.txt` | 拖垮主线程 `4 ms`；`player.json` 不在清单内导致崩溃时背包与箱子撕裂；无白名单的孤儿回收会误删这 6 个文件 |
| `network/src/authority/state.rs`、`network/src/save_read/drops.rs` | `state.rs` 硬编码 `state.runtime-meta.mws` 且 `save_boundary` 本身是写手；`drops.rs` 硬编码旧 `.mws` 路径 | v2 下会静默跳过读档或把写入拆裂 |
| `backup::create_backup` | 退出时逐文件同步拷贝整个目录 | 退出变慢；留两代时会直接翻倍 |

核心风险：现在 `world.txt`、各域文件、区域文件以及桌面侧车文件各自落盘，互相之间没有“同一时刻”的概念。一旦后台合并写、中途崩溃，就会读到名称表、玩家位置、区块、机器库存分属不同时刻的混合状态（物品复制或消失）。所以必须先有“一代”的概念，再谈后台化。

## 2. 目标与不变量

1. **读档只认完整写完的一代**：崩溃或断电后，读到的要么是上一代，要么是新一代，不会混读。
2. **已落盘的文件永不原地改写**：新一代写新文件，旧文件在新一代完整落盘且无读者占用后才回收。
3. **主线程只做轻量交接**：主线程不碰文件系统，也不在主线程做区块 32,768 格 RLE 编码（只交接 `Arc<Chunk>`、脏域字节与不可变引用）。退出与手动存档的 `barrier` 等待除外；十万级单域活跃机器的序列化开销单列后续大域分片/写时复制快照子项解决（见 8.3 节）。
4. **未改的域和区域不重写、不重新 fsync**。
5. **不改变玩法语义**：存档字节内容与现在逐域相同，只改变磁盘组织与提交方式。
6. **读写分离**：写盘期间不阻塞区块流式读取。
7. **清单继承与受管回收边界**：第 `N` 代清单必须继承第 `N-1` 代清单中本次未覆盖的全部域和区域（除非调用显式删除接口），保障 `kept_domains`、停用模块与休眠玩法包永不丢失；孤儿文件清理只允许触及受管文件前缀，绝不删除桌面侧车文件或其他未知文件。

不在范围：区块内部编码、名称表规则（沿用“只增不改”）、生成器钉选、云同步。

## 3. 代号与清单

### 3.1 目录布局（新格式，`world.txt` 版本 2）

区域文件与现行代码（`crates/mw-save/src/region.rs`、`RegionPos = [i32; 3]`）保持一致，采用**三维**坐标：

```text
world.txt                        不可变的“身份桩”：魔数、格式版本 2、layout=manifest。创建时写一次
save.<N>.manifest                第 N 代清单，规范文本格式，写好后不再改
world.<N>.txt                    第 N 代的世界元数据（种子、名称表、出生点、records、玩家位置）
r.<x>.<y>.<z>.<N>.mwr            三维区域文件，文件名里带写出它的代号（如 r.0.0.0.7.mwr）
state.<domain>.<N>.mws           状态域文件，文件名里带写出它的代号
```

`world.txt` 版本 2 桩文件精确语法（供 `WorldMeta::from_text` 和 `mw-migrate` 无歧义识别）：

```text
mw-world-save 2
layout manifest
```

- `world.txt` 保留，是因为存档列表、损坏预检、管理与联机读取方都用它判定“这是一个存档”。桩文件版本为 2，旧版本程序读到会按版本过新拒绝打开，不会把新档误当旧档。
- 文件名里带代号：新一代写新名字，**从不覆盖**。若区域 `(0,0,0)` 在第 7 代写出后未改动，第 8 代清单仍引用 `r.0.0.0.7.mwr`。
- **第 2 步必须同步迁移的全部读写调用方清单**（不得遗漏）：
  - `client/desktop/src/storage/worlds.rs`（`check_continue_world`：不再直接解析 `world.txt` 校验 `spawn`/`overrides`，改走 `mw-save` 只读元数据接口）；
  - `client/desktop/src/storage/roots.rs`（存档列表信息读取）；
  - `client/desktop/src/overlay/home.rs`（`claims` 特性：禁止在游戏运行中无 `SaveLock` 另开第二个 `DirStore::open`，收口到当前会话 `Saving` 句柄）；
  - `network/src/save_read.rs` 与 `network/src/save_read/drops.rs`（去掉硬编码三维旧名与旧 `.mws` 名，改经 `mw-save` 只读清单接口读取）；
  - `network/src/authority/state.rs`（去掉硬编码 `state.runtime-meta.mws` 探测，`save_boundary` 改为走显式事务提交将脏区块、`authority-sessions` 与 `world` 合并为一代）；
  - `crates/mw-save/src/manage.rs`（`summarize_world` 读最新清单对应的 `world.<N>.txt`；`update_display_name` 改为提交新代元数据而非原地覆写 `world.txt`）；
  - `crates/mw-save/src/store.rs`（`fork_terrain` / `copy_terrain` 适配三维 `.N.` 文件名与清单）；
  - `crates/mw-save/src/backup.rs`（`create_backup` 按最新清单拷贝，避免留两代导致备份翻倍）；
  - `apps/mw-headless/src/main.rs` 与 `terrain.rs`（将 `world.save(&mut output)` 与 `output.update_meta(...)` 收敛到单次事务提交）；
  - `client/desktop/src/voxel_app/flow.rs`、`storage.rs`、`overlay/persist.rs`（侧车文件 `player.json`/`map.bin`/`waypoints.txt`/`vitals.txt`/`diet.txt`/`cheats.txt`：第 2 步先通过孤儿回收白名单保护，第 2/3 步按第 11 节拍板决定是否将玩家背包与体征并入 `StateStore` 以消除撕裂和主线程 `fsync`）。

### 3.2 清单内容（规范文本格式）

为避免“文本或二进制”的二义性，第 2 步定死为**规范文本格式** `save.<N>.manifest`（UTF-8、`\n` 换行、按坐标/域名升序排列，便于排错、差异比对与崩溃测试）：

```text
mw-save-manifest 2
gen <N>
prev <N-1 或 none>
time_ms <game_time_ms>
meta <world.<N>.txt> <byte_len> <checksum_hex>
region <x> <y> <z> <filename> <byte_len> <checksum_hex>
domain <domain_name> <filename> <byte_len> <checksum_hex>
checksum <trailing_checksum_hex>
```

- 除末尾 `checksum` 行外的所有字节参与校验和计算（末尾校验和覆盖清单自身）。
- 读侧遇到未知行或版本号高于支持值，按 `SaveError::Version` / 格式损坏拒绝。

**维度命名空间**（落实 [dimensions.md](dimensions.md) 第 4 节，已在 `mw-save` 实现）：

- 主维度 `base-overworld`（`MAIN_DIM`）的文件和清单行与上面完全相同；只有主维度时清单与单维度时逐字节相同。
- 其他维度先声明 `dim <FileSlug>` 行，文件行多一个维度字段：`region <slug> <x> <y> <z> <文件> <字节> <校验和>`、`domain <slug> <域> <文件> <字节> <校验和>`，按字段数与主维度的行区分。声明过的维度即使没有文件也保留。
- 磁盘名：`r.<slug>.<x>.<y>.<z>.<N>.mwr`、`state.<slug>.<域>.<N>.mws`。`FileSlug` 必须匹配 `^[a-z0-9_]+-[a-z0-9_]+$`（命名空间加名称，恰好一个 `-`，例如 `base-overworld`、`industry-deep_space`；`mining`、`a--b`、`-` 非法）。域名允许 `[a-z0-9_-]`。两者都不含 `.`，所以按字段数可区分，同一代号下不同维度的同坐标区域不会重名。清单解析、事务提交、文件命名和孤儿回收共用同一个校验函数 `valid_slug`。
- 回收白名单（`is_managed`）认识带维度的名字，仍不碰 `map.bin`、`map.<slug>.bin` 等清单外文件。
- **文件归属校验**：解析清单时，每个文件名必须恰好等于该记录（维度、坐标或域名）的规范文件名，代号在 `1..=gen` 之间（允许继承历史代文件）；同一文件不得被两条记录引用；重复的头行、`dim` 行或记录行一律拒绝；`dim` 行必须声明过才能被记录使用，主维度不能被声明为额外维度。
- **格式版本**：只有主维度时清单头仍是 `mw-save-manifest 2`，与单维度逐字节相同；出现额外维度时写 `mw-save-manifest 3`。读侧先看头部版本、再验校验和：版本高于本程序支持值返回 `SaveError::Version`，`GenStore::open` 遇到它**直接拒绝打开，不退回上一代**；校验和或内容损坏才允许退回上一代。
- **旧开发版保护（#1075 已落实）**：本设计之前构建的开发版 `GenStore` 把任何解析失败当损坏并退回上一代。因此清单第一次要出现额外维度（版本 3）之前，`CommitTx` 先把 `world.txt` 桩升到 `mw-world-save 3`（原子替换并落盘，先于清单）；旧程序读到版本 3 桩直接按版本过新拒绝。读侧用 `is_generational_stub` 同时认版本 2 和 3 两种桩。

### 3.3 读档规则

1. 列目录，找出所有 `save.<N>.manifest`，按 `N` 从大到小。
2. 取最大的 `N`：清单自身校验通过，且它引用的每个文件都存在、字节数相符，才算完整。
   - **元数据和状态域**：在开档时核对完整校验和。
   - **区域文件**：默认开档仅核对存在性与字节数，同时提供明确选择（见第 11 节 #11）——推荐在**开档后启动后台巡检任务校验第 `N` 代全部区域文件，巡检通过前钉住第 `N-1` 代不回收**；若不启用巡检，则两代机制的设计承诺必须诚实收窄为“防护崩溃、半截写、元数据/状态域损坏及区域文件缺失/截断”，而非承诺防护未访问区域的同长静默位翻转。
3. 第 `N` 代不完整就退到 `N-1`，并记入 `problems` 给界面提示；都不完整才报“存档损坏”，交给现有的损坏隔离和备份恢复流程（`.corrupt` 改名、`restore_backup`）。
4. 不存在任何清单、但有旧布局 `world.txt`（版本 1）：按第 7 节旧档处理。
5. 不需要“指针文件”或原地改名的“当前代号”文件；唯一的提交点是校验完整的 `save.<N>.manifest` 的出现。

### 3.4 写入顺序、继承与回收

1. **继承基线**：以当前已提交的第 `N-1` 代清单（若有）为底，保留本次 `SaveBatch` 未覆盖的全部 `region` 与 `domain` 条目（含停用模块/休眠包的 `kept_domains`）；只有调用显式删除接口时才移除对应条目。
2. **写新文件**：把本代脏文件（新元数据、脏区域、脏域）写到临时名 `*.tmp`，写完各自 `fsync_file`。
3. **落最终名**：把临时名改名为带代号 `N` 的最终名（新名字，绝不覆盖旧文件），在 POSIX 平台执行 `fsync_dir`。
4. **提交清单**：写 `save.<N>.manifest.tmp`，`fsync_file`，改名为 `save.<N>.manifest`，在 POSIX 平台执行 `fsync_dir`。**到这里新一代才算提交**。
5. **回收（GC）**：保留最近两代（`N` 和 `N-1`）清单及它们引用的文件（若启用后台巡检，则 `N-1` 需等巡检通过后才可释放），其余受管旧文件删除。回收失败只记问题，不影响存档有效性。
6. **受管孤儿清理**：只在持 `SaveLock` 的 `open_writable` / `cleanup_orphans` 中清理上次崩溃遗留的 `*.tmp*` 和不被保留清单引用的受管文件。**严格白名单**：只允许匹配 `save.*.manifest`、`world.*.txt`、`r.*.*.*.mwr`、`state.*.mws` 及对应 `*.tmp*`；`player.json`、`map.bin`、`waypoints.txt`、`vitals.txt`、`diet.txt`、`cheats.txt` 等非受管文件一律跳过。`open_readonly` **绝不修改或清理目录**。

### 3.5 与现有机制及 `DirStore` 接口的关系

- **停用 `_alt` 写入翻转（第 2 步完成，不延后）**：`mw-runtime::persist::save_world` 现行 `slots::next_slot` 每次在 `<id>` 与 `<id>_alt` 间翻转写入键；若第 2 步保留该行为，未改动的运行时域每代换名，会直接打穿脏域内容跳过，并因清单继承导致每个域永久滞留双份文件。因此**第 2 步在目标存储支持清单代号时固定写主槽（slot 0）**；读侧仍保留对旧布局 `_alt` 槽的兼容读取。同时避免每次 `save_world` 为了算 `next_slot` 多读一次 `runtime-meta`。
- **`DirStore` 显式事务接口（不破坏既有 `StateStore::write_state` 契约）**：
  - 不允许把 `StateStore::write_state` 静默改成“只缓冲不落盘”（这会破坏只调用 `world.save(&mut store)` 的独立调用方与测试）。
  - 新增显式只读/可写打开入口：`DirStore::open_readonly`（不清理、不改写目录）与 `DirStore::open_writable`（需配合 `SaveLock`）。
  - 新增显式提交事务：`DirStore::begin_commit(&mut self) -> CommitTx`（实现 `ChunkStore`、`StateStore`、`update_meta`），由 `tx.commit()` 统一推进一代；单独调用 `DirStore::write_state` / `flush` 的简单工具/测试仍各自立即提交一代，保持向后兼容。
- **维度作用域**：`DirStore::in_dimension(slug, f)` 把读写临时指向某个非主维度（区块、状态域、`domain_file_name`、`read_saved_cells`），`declare_dimension` 声明空维度；`flush`、批次、`commit_batch` 与后台写盘都把各维度并进同一次提交。旧布局没有维度命名空间，作用域内的访问直接报错，不会退回主维度的文件。
- `SaveLock` 仍保证同一时间只有一个进程写同一存档；`mw-migrate` 的备份加日志事务仍用于格式升级。

## 4. 脏域与脏区块

### 4.1 状态域

- **现状核实**：`mw-runtime` 节点里的 `node.dirty` 在每次 `tick` 末尾会被清零（`crates/mw-runtime/src/world/exec.rs`），**不能**作为跨 30 秒存档的脏标记；`client/play` 中大量域（`actors_save`、`industry_save`、`factory_state`、`vault_disks`、`packs`、`wells`、`runtime_local`）直接调 `store.write_state`，不经过 `mw-save::Persist`。
- 脏域判定分两层：
  1. **修订号提示（优先跳过序列化）**：写侧统一维护 `(domain, last_saved_revision)`。`mw-runtime` 直接读持久化递增的 `node.revision`（并核查所有持久化变动均触发修订递增）；`mw-save::Persist` 增加默认方法 `fn revision(&self) -> Option<u64> { None }`，第 3 步为重型域与直写域补齐修订号。返回 `Some(r)` 且与上次已提交修订相同时跳过序列化。
  2. **无碰撞内容比对（第 2 步即生效）**：对未提供修订号或修订号已变的域，序列化后先比较 `(byte_len, checksum)`，命中后再与内存缓存的上一代 `Arc<[u8]>` 做**逐字节比对（`memcmp`）**，完全一致才跳过写盘与 `fsync`。不再单独依赖 64 位 FNV-1a 判等，消除碰撞导致的静默漏写风险。
- **校验和口径**：现行 `.mwr`/`.mws` 内部用 32 位 FNV-1a，`mw-runtime::persist` 用 64 位 FNV-1a。第 2 步统一由清单层提供一致的校验和实现；第 4 步优先采用**零外部依赖**的查表快速校验和（保持 `tools/check_structure.py` 中 `mw-save` 仅依赖 `mw-world` 的约束；若确需引入外部哈希 crate，须单列同步修改 `check_structure.py` 白名单）。

### 4.2 区块（统一未提交表 + 单调序号）

- `pending` 是全部未提交脏区块的**唯一事实来源**，无论是 `Saving::evicted`（卸载）还是 `ChunkStreamer::take_modified`（周期存档），都必须先写入 `pending`：
  ```text
  pending: BTreeMap<ChunkPos, (u64 /* seq */, Arc<Chunk>)>
  ```
- **解决并发覆盖丢块**：每次插入递增全局单调 `seq`。`SaveBatch` 携带 `(ChunkPos, seq, Arc<Chunk>)`。写盘线程确认第 `N` 代提交完成后，主线程（或受保护的协调表）仅在 `pending.get(&pos).seq == batch_seq` 时才删除该项；若在途期间同一区块被重访修改为更高序号，新版本安全保留。
- **解决批次合并与失败重试丢块**：因为 `take_modified()` 会立刻清空流式线程里的脏集，只有统一沉淀在 `pending` 中，第 5.2 节的“跳过合并”和第 5.3 节的“失败重试”才不会丢失被抽走的改动区块。
- **背压策略（明确软/硬上限）**：
  - **软上限**（64 MiB 或 8,192 个区块，先到为准）：立即提前触发一次后台提交，不阻塞主线程。
  - **硬上限**（128 MiB 或 16,384 个区块，先到为准）：若此时后台 1+1 通道仍满载（如磁盘卡顿/持续写入失败），**暂停卸载脏区块**（保留在内存并降低流式加载速率）同时向 HUD 提示“磁盘写入落后”。绝不静默丢块，也不在非 `barrier` 场景阻塞主线程。

## 5. 后台写盘

### 5.1 交接批次

主线程交给写盘线程的是**不可变批次**，不含可变引用或锁。区块 RLE 编码（32,768 格扫描）**移至后台写盘线程执行**：

```text
SaveBatch {
    generation:  u64,
    meta:        Arc<[u8]>,                        // 本代 world.<N>.txt 的字节
    domains:     Vec<(String, u64, Arc<[u8]>)>,    // (域名, rev_or_seq, 已序列化字节)
    chunks:      Vec<(ChunkPos, u64, Arc<Chunk>)>, // (坐标, seq, 共享不可变区块)
    to_saved:    Arc<[BlockId]>,                   // 方块编号到存档编号的只增映射表快照
    removed:     Vec<String>,                      // 显式删除的域/区域（默认空）
    barrier:     bool,                             // 退出或手动存档：调用方等待落盘
}
```

### 5.2 线程、读写分离与跨平台文件生命周期

- 一个写盘线程，一个有界通道（容量 1 个在途批次 + 1 个排队批次）。批次在途时再触发自动存档，合并进最新 `pending` 与未落盘脏域重发，不排长队。
- `SavedSource` 把全局 `Mutex<DirStore>` 拆成：
  - **读侧** `RegionReader`（区域索引缓存 + 统一 `pending` 只读视图）：读区块只持短读锁，先查 `pending`，未命中再读清单对应的 `.mwr`，不被写盘挡住。
  - **写侧** `Committer`（写盘线程独占）：提交成功后原子切换读侧的区域索引快照，并返回已提交的 `(pos, seq)` / `(domain, rev)` 回执用于安全清理 `pending`。
- **跨平台文件句柄规则（兼容全部桌面目标平台）**：
  - 读侧**不得跨提交长期持有打开的 `File` 句柄**（在部分桌面平台，持有打开句柄会导致 `remove_file` 因共享锁冲突失败）。采用“按次短读即关（内存缓存索引/页）”或“引用计数快照归零后延迟删旧文件（失败留待下次提交/打开重试）”。
- 写盘线程是 I/O 线程，不属于模拟线程预算，不影响模拟可重复性。

### 5.3 错误与关闭

- 写盘失败：不清理 `pending` 和未提交脏域标记，保留待提交内容，下次自动存档合并重试；连续失败 3 次在 HUD 明确提示，不丢数据、不退出。
- 退出、返回标题、手动存档使用 `barrier`：等待写盘线程完成当前提交，界面显示“正在保存”。
- 进程被强杀：靠清单提交点，最多丢失最后一次已提交代号之后的改动。

## 6. 合并 fsync 与跨平台语义

正确性要求只有两条：清单落盘之前，它引用的所有文件内容必须已落盘；清单改名之后目录状态尽可能持久化。

- `SaveIo::fsync_dir` 明确按平台区分：POSIX 平台（`#[cfg(unix)]`）对目录句柄执行 `sync_all`；非 POSIX 平台（`#[cfg(not(unix))]`）由于系统不支持对目录句柄 `sync_all`（会报权限拒绝），沿用 `crates/mw-migrate/src/dirfs.rs` 的现有做法作为 no-op。
- **方案 A（推荐起步）**：每个**脏**文件写临时文件并 `fsync_file`，统一改名后 `fsync_dir`，再写清单 `fsync_file`、改名、`fsync_dir`。典型自动存档从 15–80 次降到个位数。
- **方案 B（备选）**：一代打包成单个 `gen.<N>.pack`，仅 3 次 `fsync`。等方案 A 的基准证明延迟/写放大确实成问题再评估。
- 不做：去掉 `fsync` 或改成延迟 `fsync` 换速度。

## 7. 旧档兼容（`v1 -> v2` 独立布局升级事务）

**现状限制**：现有 `mw-migrate` 的 `Scope::Meta` 只能做单文件字符串变换（`Payload::Meta(String) -> Payload::Meta(String)`），`transaction.rs` 只支持同名原地改写，`journal.rs` 与 `plan.rs` 会把 `save.0.manifest`、`world.0.txt`、三维 `.0.mwr`、`state.*.0.mws` 全部判为 `Unknown` 并拒绝恢复，且 `WorldMeta::from_text` 读到无 `seed` 的 v2 桩 `world.txt` 会报 `MetaCorrupt`。因此 **v1→v2 不能写成 `Scope::Meta` 的 `Migration` 步骤**。

正确设计：

1. **新增 `LayoutUpgrade` 事务路径**：在 `mw-migrate` 新增直接操作 `&mut dyn SaveFs` 的布局升级执行器，与逐文件 `Migration` 步骤解耦。
2. **扩展日志与识别规则**：
   - `mw-migrate/src/plan.rs` 识别三维 `r.<x>.<y>.<z>.<N>.mwr`、`state.<domain>.<N>.mws`、`world.<N>.txt`、`save.<N>.manifest`；
   - `mw-migrate/src/journal.rs` 支持记录“新建文件”与“替换桩文件”，崩溃恢复时按日志幂等删除半成品新文件或恢复旧桩；
   - `needs_upgrade` / `codec.rs` 识别 `mw-world-save 2` / `layout manifest` 桩，避免下次打开误报 `MetaCorrupt`。
3. **升级步骤（安全不破坏旧文件）**：
   - 先做 `backup.v1.<stamp>` 备份并写升级日志；
   - 将现有 `r.<x>.<y>.<z>.mwr`、`state.<domain>.mws`（含旧 `_alt` 归并结果）以**硬链接优先、失败自动回退同步拷贝**的方式生成 `.0.` 代文件（不原位改名破坏旧文件，兼容跨卷/不支持硬链接的文件系统）；
   - 生成 `world.0.txt` 与 `save.0.manifest` 并核对校验和，`fsync` 完毕；
   - 最后原子替换 `world.txt` 为版本 2 桩；
   - 升级中途任意点崩溃，只要 `world.txt` 仍是版本 1，旧布局文件全部完好且可直接读；替换完成后的第 1 次正常存档提交第 1 代并由受管 GC 按规则回收旧无代号文件。
4. **回退与往返**：不提供“新档降级写回旧布局”；需要回退用升级前备份恢复。只读侧在过渡期内保留旧布局读取能力。

## 8. 崩溃一致性测试与基准

### 8.1 可注入的 I/O 层

`mw-save` 新增 `SaveIo` trait（`create`、`write`、`fsync_file`、`rename`、`remove`、`fsync_dir`、`list`、`read`）。测试用 `FaultIo` 维护“已持久”和“易失”两份状态，支持在任意第 `k` 次操作前/中注入崩溃与随机前缀撕裂写入（`mw-save` 不依赖 `mw-migrate`，不复用其 `MemFs`）。

### 8.2 必测用例

1. **逐点崩溃**：第 `N` 代每个 I/O 操作序号 `k` 全部遍历注入崩溃，读档摘要必须恰好等于 `N-1` 或 `N`。
2. **撕裂写入**：对每个文件注入半截内容，读档仍得到 `N-1` 或 `N` 并记入 `problems`。
3. **停用模块/休眠包留存（`kept_domains`）**：禁用模块或玩法包后连续存档 ≥4 代并触发 GC，重新启用后原状态字节完整无损。
4. **孤儿回收白名单**：目录中预置 `player.json`、`map.bin`、`waypoints.txt`、`vitals.txt`、`diet.txt`、`cheats.txt` 与无关用户文件，触发 `cleanup_orphans`，确认非受管文件一个不少、受管 `*.tmp` 与过期代文件清理干净。
5. **`pending` 并发序号与合并/重试**：确定性单步调度模拟「卸载 v1 → 批次 N 在途 → 重访改 v2 再卸载 → 批次 N 完成」，确认 v2 不丢；模拟批次合并与写盘失败重试，确认 `take_modified()` 抽走的脏区块不丢。
6. **只读打开安全性**：`open_readonly` 在含 `*.tmp` 与孤儿文件的目录上打开，确认零文件创建/删除/改名。
7. **读写分离与背压**：写盘卡在 `fsync` 时 `SavedSource::generate` 仍能读旧代和 `pending`；模拟超过硬上限时暂停卸载脏区块且不丢块。
8. **`LayoutUpgrade` 逐点崩溃**：对 `v1 -> v2` 升级事务逐点注入崩溃，确认要么旧布局完整可读、要么新布局完整可读。
9. **等价性**：同一段随机编辑序列分别走“全量同步写”和“脏域+后台写”，读档后世界摘要与工业摘要逐步一致（线程数 1/2/4 一致）。

### 8.3 基准与分层验收口径

- 场景：`apps/mw-headless/examples/` 新增存档基准，输出主线程阻塞 P50/P99、`fsync` 次数、写入字节数、后台写盘延迟、硬件信息。
- **验收分层（避免设计目标与验收门槛自相矛盾）**：
  - **本单（#1075）门槛**：常规脏集 + 区块卸载 + 后台区块编码与 I/O 异步化，主线程阻塞 **P99 < 4 ms**。
  - **另单跟踪**：十万级**单域活跃机器**（每 30 秒必脏、`revision()` 无法跳过）的主线程序列化耗时，需通过后续「大域分片 / 写时复制快照」子项独立达标，不在本单同步主线程序列化假设下硬卡 4 ms。

## 9. 四步 PR 计划

1. **设计文档（本 PR）**：按源码审核修订并经维护者确认第 11 节。
2. **清单代号 + 停用 `_alt` 翻转 + 脏域比对 + 合并 fsync（仍同步）**：
   - `mw-save`：新增 `SaveIo`、`FaultIo`、三维 `.N.` 布局、规范文本清单、继承规则、白名单孤儿回收、`open_readonly`/`open_writable`、`begin_commit()` 显式事务、`create_backup` 按清单拷贝、`manage.rs` 与 `fork_terrain` 适配。
   - `mw-runtime::persist`：新布局下固定写主槽（停用 `_alt` 翻转），保护 `kept_domains` 继承。
   - `mw-migrate`：新增 `LayoutUpgrade` 事务路径与日志扩展，更新 `plan.rs`/`codec.rs`/`needs_upgrade`。
   - 调用方迁移：`check_continue_world`、`overlay/home.rs` 收口、`network/src/save_read{,/drops}.rs`、`network/src/authority/state.rs`、`apps/mw-headless/src/{main,terrain}.rs`。
   - 补齐 8.2 节同步侧全部崩溃/留存/白名单测试与基线基准。
3. **后台写盘 + 后台区块编码 + 读写分离**：
   - `SaveBatch` 移交 `Arc<Chunk>` + `to_saved` 表，后台执行 `encode_chunk`；
   - 统一带单调 `seq` 的 `pending` 表与 64/128 MiB 软硬背压；
   - `SavedSource` 读写分离（短读关句柄或引用归零延迟删）；
   - `Persist::revision()` 默认方法与重型域/直写域修订号接线。
4. **后台备份已完成；区域增量与校验和加速另单（需先实测）**：
   - 已做：`create_backup` 对不可变受管文件硬链接优先、失败退回拷贝，侧车文件仍拷贝；`create_backup_background` 在后台线程创建。
   - 未做，转后续 Issue：区域文件按区块增量追加/压紧、零依赖查表快速校验和。两项都会改文件或清单格式（需版本号与双读），收益要靠基准定：`apps/mw-headless/examples/save_bench.rs`（`cargo run --release -p mw-headless --example save_bench`）已给出同步与后台两种模式的主线程阻塞与落盘耗时，实测另做。

## 10. 模块边界

- `mw-save`：拥有 `SaveIo`、清单、代号、`DirStore`（`open_readonly`/`open_writable`/`begin_commit`）、`SaveBatch`、`Committer`、`RegionReader`、`backup`、`manage`。仍只依赖 `mw-world`。
- `mw-migrate`：拥有 `LayoutUpgrade`（`v1 -> v2`）与日志/恢复规则，依赖 `mw-save`，方向不变。
- `mw-runtime::persist`：通过 `StateStore` 写域，不感知文件名与代号；支持新布局固定主槽与脏域修订跳过。
- `client/play`、`client/desktop`、`network`、`apps/mw-headless`：只负责接线，不再绕开 `mw-save` 硬编码 `world.txt` / `.mwr` / `.mws` 路径，也不再并发无锁打开第二个 `DirStore`。
- 不新增反向依赖；新源文件均 ≤300 行且 ≤24 KiB。

## 11. 需要维护者拍板的事项与推荐

| # | 问题 | 选项 | 推荐 |
| --- | --- | --- | --- |
| 1 | 磁盘布局 | A：不可变代文件加规范文本清单（本文）；B：原地改写加事务日志 | **A**。崩溃恢复更简单，支持读写分离 |
| 2 | 保留几代 | 1 代 / 2 代 / 3 代 | **2 代**。兼顾磁盘占用与坏一代回退 |
| 3 | 被卸载脏区块是否立刻落盘 | 立刻（现状）；进统一 `pending` 随下一次提交（64/128 MiB 软硬上限） | **进统一 `pending`**，彻底消除卸载阻塞 |
| 4 | 自动存档间隔 | 保持 30 秒 / 改成 60 秒 | **保持 30 秒** |
| 5 | fsync 方案 | A：每脏文件各 fsync + POSIX 目录 fsync；B：打包文件 `gen.<N>.pack` | **A**，基准证明需要再评估 B |
| 6 | 旧档升级时机 | 打开时自动升级（带备份）；提示确认 | **自动升级并留备份**，与 #976 一致 |
| 7 | 不提供新档降级写回旧布局 | 同意 / 提供导出工具 | **同意不提供**，回退用升级前备份 |
| 8 | 修订号提示接口 | `Persist` 加默认方法 `revision()` / 另起 trait | **默认方法**，同时补直写域写侧修订表 |
| 9 | “等待落盘”提示 | 只在退出、手动存档等待并显示“正在保存” | **同意** |
| 10 | 桌面侧车文件是否并入 `StateStore` | A：并入；B：保持独立 | **已定**：`player.json`、`vitals.txt`、`diet.txt`、`cheats.txt`、`waypoints.txt` 并入清单（旧档首次打开从旧侧车文件导入）；`map.bin` 是可重建的大体积缓存，保持独立文件，只受回收白名单保护，由后台独立写 |
| 11 | 区域文件静默位翻转防护 | A：开档后台巡检并钉住 `N-1`；B：收窄口径 | **已定 A**：复用后台写盘线程低优先级扫描第 N 代区域校验和，只钉住开档时的那一个 N-1，巡检通过后立即恢复正常回收，不阻塞后续提交，不拖慢开档（#1020 的热重进目标） |

## 12. 风险

- **大域主线程序列化**：十万级单域活跃机器每 30 秒必脏，仅异步 I/O 不能把该域序列化降到 `4 ms` 以下，需在后续「大域分片/写时复制快照」子项独立治理。
- **跨平台文件锁与目录同步**：非 POSIX 平台不允许对目录句柄 `sync_all`，且打开中的文件句柄会阻止删旧文件；第 2、3 步须在多平台 CI（含 #1023 覆盖平台）验证。
- **全部外部读写方迁移**：除 `network/src/save_read.rs` 外，必须同步迁移 `authority/state.rs`、`overlay/home.rs`、`check_continue_world`、`manage.rs`、`fork_terrain`、`backup.rs`、`mw-headless`，任一遗漏都会在新档下失败或写坏清单。
- **文件数量与瞬时磁盘占用**：两代并存期间变更区域短暂占双份空间；第 4 步增量压紧后进一步缩小。
- **未含实测数字**：第 2 步先补基线基准，再决定是否需要方案 B 及调整软硬上限。
