# 存档格式升级与世界生成器多版本共存设计

> 状态：PR 1 设计定稿与基础接口落地（对应 Issue #976，基于 `3653bfa`）。
> 约束：遵循[决策 0007](../../decisions/0007-platform-and-dlc.md) 与[决策 0006](../../decisions/0006-foundation.md)，底座不依赖任何玩法包，只提供通用的存档迁移与生成器版本钉选机制。

## 1. 现状核对（`3653bfa`）

| 位置 | 现状 | 问题 / 已有能力 |
| --- | --- | --- |
| `crates/mw-save/src/meta.rs:8,71-76` | `FORMAT_VERSION = 1`；版本 `0` 报 `Corrupt`，版本 `> FORMAT_VERSION` 报 `SaveError::Version` | 无旧版自动升级入口；`WorldMeta::records` 已支持任意键值记录 |
| `crates/mw-save/src/region.rs:11,64-69` | `const VERSION: u32 = 1`；版本 `0` 报 `Corrupt`，版本 `> VERSION` 报 `SaveError::Version` | 区域文件同样没有旧版升级入口 |
| `crates/mw-worldgen/src/hash.rs:4,14-23` | `GENERATOR_VERSION = 1`；`hash3` 直接混入常量 `GENERATOR_VERSION` | 无法在不改全局常量的前提下按旧版本重算同一种子的散列 |
| `crates/mw-mod-worldext/src/generators.rs:9-11` | `LEGACY = 1`、`EXTENDED = 2`，`lib.rs:8` 重导出 | 玩法接线层已有双版本共存原型，但缺少底座层统一的钉选格式与目录 |
| `crates/mw-migrate/src/codec.rs`、`plan.rs` | `#963`（`d795c02`）已对齐运行期域帧格式（`base-`/`base:`、`runtime-meta`）及 `_alt` / `_corrupt` 规则 | 已具备探测、拓扑计划、备份、日志恢复与失败回滚，但缺少只读预判与目录级升级入口 |

依赖方向核对：`mw-migrate` 直接依赖 `mw-save`（`crates/mw-migrate/Cargo.toml`）。因此 `mw-save` 不能反向依赖 `mw-migrate`（否则产生循环依赖）；自动升级编排必须位于 `mw-migrate` 或更高层的宿主模块中。

## 2. 方案与取舍

### 2.1 存档格式升级策略：复用 `mw-migrate`

不另起炉灶，直接复用 `mw-migrate` 已有的事务模型：

1. **逐版本迁移函数**：按 `Scope`（`Meta`、`Region`、`State(domain)`）和起始版本 `from` 在 `Registry` 中登记单步迁移；`plan` 在写入前要求从 `from` 到 `target` 的路径完整，缺失则整库拒绝（`Refusal::NoPath`）。
2. **只读预判**：新增 `mw_migrate::needs_upgrade(fs: &dyn SaveFs, targets: &Targets) -> Result<bool, Refusal>`。不依赖迁移注册表，直接检查探测结果：
   - 存在 `migrate.journal` → 需要恢复/升级（`Ok(true)`）；
   - 元数据缺失、校验失败或版本缺失 → `Err(Refusal::MetaCorrupt(_))`；
   - 任一可验证文件版本高于目标版本 → `Err(Refusal::TooNew { .. })`；
   - 任一文件版本低于目标版本，或非元数据文件校验损坏需隔离 → `Ok(true)`；
   - 否则 `Ok(false)`。
3. **目录级升级入口**：新增 `mw_migrate::upgrade_dir(dir: &Path, registry: &Registry, targets: &Targets, options: &Options) -> Result<Report, std::io::Error>`。校验目录存在且为目录后构造 `DirFs` 并调用 `migrate`，保持原有“先备份到 `backup.v<ver>.<stamp>`、写日志、先迁区域与域状态再最后替换 `world.txt`、失败按日志回滚”的事务语义。
4. **不在 `mw-save` 内隐式改写旧档**：`mw-save` 继续保持纯读写与版本门禁；由宿主在打开存档前显式调用 `needs_upgrade` 与 `upgrade_dir`，避免库层产生意外的磁盘写入与依赖环。

### 2.2 世界生成器多版本共存

1. **版本化散列**：在 `crates/mw-worldgen/src/hash.rs` 新增 `hash3_versioned(version, seed, purpose, x, y, z)` 与 `hash2_versioned(version, seed, purpose, x, z)`；原 `hash3` 委托给 `hash3_versioned(GENERATOR_VERSION, ...)`，确保 v1 输出逐位不变。
2. **元数据钉选（`generator.version` / `generator.preset`）**：在 `crates/mw-worldgen/src/versioning.rs` 约定两个记录键：
   - `RECORD_GENERATOR_VERSION = "generator.version"`
   - `RECORD_GENERATOR_PRESET = "generator.preset"`（默认值 `DEFAULT_PRESET = "standard"`）
   - `read_pin` 对缺失键回退为 `v1 / standard`（兼容所有历史存档）；版本为 `0` 或非无符号整数、预设为空或纯空白时返回错误。
   - `write_pin` 将 `GeneratorPin` 写入 `WorldMeta::records`。
3. **泛型目录 `GeneratorCatalog<G>`**：
   - `register(version, factory)` 拒绝版本 `0` 与重复版本，工厂签名为 `Fn(i64, &str) -> Result<G, String> + Send + Sync + 'static`（接收种子与预设名）。
   - `create(&pin, seed)` 按钉选版本分发，未注册或版本为 `0` 时显式报错，绝不静默回退到其他版本（防止新旧区块接缝）。
   - 提供 `supports`、`versions`（升序）、`len`、`is_empty`。

### 2.3 旧版本保留与回归测试

- **默认保留策略**：只要对应版本的存档格式仍受支持，其生成器版本就在 `GeneratorCatalog` 中保留只读复现实现；移除旧版本必须先提供明确的迁移路径或离线导出方案，并单独评审。
- **固定种子回归**：为每个保留版本维护固定种子、跨原点区块坐标（含负坐标）的 `digest` 断言，确保同一版本跨重构逐位一致，同时验证相邻版本输出互不相同。

## 3. 边界与不变量

- `mw-worldgen` 与 `mw-migrate` 不引入线程创建或系统时钟调用，所有函数只依赖显式输入。
- `mw-migrate::needs_upgrade` 只读，不创建临时文件或修改目录内容。
- 已选定并写入 `world.txt` 的 `generator.version` 与 `generator.preset` 在正常打开时不得被自动切换。
- 本阶段不修改 `crates/mw-save/**`，也不更改 `mw-worldgen` 现有地形生成结果（`v1` 散列与区块摘要逐位不变）。

## 4. 三阶段 PR 拆分

1. **PR 1（本 PR）**：本设计文档、`mw-worldgen` 版本化散列与 `versioning` 模块、`mw-migrate` `upgrade` 模块及对应集成测试。
2. **PR 2**：在高于 `mw-save` 的宿主/存储适配层提供 `open_or_upgrade`（或等价打开封装），统一串联“锁目录 → `needs_upgrade` → `upgrade_dir` → 校验 `generator.version` → 打开 `DirStore`”；如未来确需 `mw-save::DirStore::open_or_upgrade`，则需先抽离无循环依赖的升级钩子接口。
3. **PR 3**：接入客户端/服务端加载入口，并补齐跨版本区块接缝与旧档端到端升级的回归夹具。

## 5. 待后续 PR 确认

- 多版本并存时，如何向玩家界面提示“该世界使用旧版生成器，可继续原貌游玩”。
- 玩法包扩展预设（例如 `mw-mod-worldext` 的 `LEGACY` / `EXTENDED`）何时统一迁移到 `GeneratorCatalog` 与 `generator.version` 记录键。
