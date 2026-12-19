# 玩法包清单、依赖顺序与兼容规则

**状态**　已完成（#983）：清单解析、元数据 v3 持久化、`World::load_with_policy` 策略、自定义命名空间校验与全部 `mw-mod-*` 清单离线检查均已落地。

## 背景与目标

按[决策 0007](../../decisions/0007-platform-and-dlc.md)与[决策 0006](../../decisions/0006-foundation.md)，`mw-game` 的模组采用编译期组合：底座（`mw-runtime` 及基础各包）不依赖、不认识任何具体玩法包；玩法包通过 `mw-mod-*` 接线模块单向接入。

本文补齐 `ModuleSet` 之上缺失的四项契约：

1. **玩法包清单**：名称、语义化版本、最低底座版本、依赖、互斥、命名空间与存档域声明。
2. **确定性加载顺序与冲突规则**：与输入顺序无关的拓扑排序及装配前拦截。
3. **存档兼容与休眠策略**：记录已装玩法包与版本，区分降级拒载与缺失包处理。
4. **底座稳定接口白名单**：明确玩法包允许依赖的 `mw-runtime` 公开面。

## 与现有实现的衔接（基线 `3653bfa`）

| 既有能力 | 位置 | 本方案衔接方式 |
| --- | --- | --- |
| 模块装配与冻结 | `crates/mw-runtime/src/module.rs` | 在 `ModuleSet` 前置 `resolve_packs`，清单解析通过后再按序装配模块 |
| 持久名称表与句柄重映射（#973） | `crates/mw-runtime/src/remap.rs` | 缺失包的旧名称仍留在 `persisted_tables` 中，重映射得到 `None` 而非零号条目 |
| 双缓冲原子存档与保留域（#966） | `crates/mw-runtime/src/persist/mod.rs` | 缺失包的数据域进入 `LoadReport::kept_domains`，字节原样保留 |
| 目录与依赖边界门禁 | `tools/check_structure.py` | 静态阻断底座依赖玩法包或接线模块之间的横向依赖 |

> **自定义命名空间**：`crates/mw-runtime/src/registry/mod.rs` 中的 `valid_id` 保持仅放行 `base:` 与 `material:`；玩法包可通过 `RegistryBuilder::allow_namespace` / `allow_plan` 或 `ModuleSet::with_pack_plan` 显式放行声明的命名空间，未声明的自定义前缀在 `ids`、`shard_id`、`freeze` 与装配阶段一律拒绝。

## 清单结构与语义化版本

所有清单类型位于 `crates/mw-runtime/src/module/manifest.rs` 并由 `mw-runtime` 根部导出：

- `SemVer { major, minor, patch }`：按 `(major, minor, patch)` 字典序比较。`satisfies(min)` 要求主版本相同且 `(minor, patch) >= (min.minor, min.patch)`。
- `PackDep { id, min_version }`：声明前置玩法包及最低兼容版本。
- `PackManifest { id, version, engine_min, deps, conflicts, namespaces, domains }`：编译期静态清单（`'static` 切片，无运行时脚本解析）。

标识规则：

- `id`、`dep.id`、`conflicts` 元素、`namespaces` 元素：非空 ASCII `[a-z][a-z0-9_]*`。
- `domains` 元素：非空，支持单段（`alpha_state`、`runtime-meta`）或 `命名空间:键` 两段格式，每段以小写 ASCII 字母开头，后续允许小写字母、数字、`_` 与 `-`。

## 确定性解析与冲突规则

`resolve_packs(engine_version, manifests) -> Result<PackPlan, PackError>` 按固定顺序执行以下检查：

1. **标识与唯一性**：先按 `id` 归入 `BTreeMap`，拒绝非法 `id`（`InvalidId`）与重复包（`DuplicatePack`）。此后全部检查均按 `id` 升序遍历，保证报错与输出顺序完全确定。
2. **底座兼容性**：要求 `engine_version.satisfies(pack.engine_min)`，否则返回 `IncompatibleEngine`。
3. **所有权独占**：跨包重复声明同一命名空间或存档域时分别返回 `NamespaceConflict`、`DomainConflict`。
4. **互斥关系**：任一方声明互斥（含自互斥）且两包同时出现时返回 `MutuallyExclusive`。
5. **依赖与版本**：依赖包必须存在（`MissingDependency`）且满足 `min_version`（`IncompatibleDependency`）。同包重复列出同一依赖时，全部版本约束都会被校验，图边去重。
6. **确定性拓扑排序**：采用 Kahn 算法并配合 `BTreeSet` 就绪队列，每步弹出字典序最小的就绪包。因此无论输入切片如何排列，输出 `PackPlan::ordered` 完全一致；若仍有未入列节点（含自依赖），返回按字典序排列的 `Cycle`。

## 存档记录与兼容策略

`SavedPacks` 保存存档中出现过的玩法包标识到 `SemVer` 的有序映射（`BTreeMap<String, SemVer>`）：

- `from_plan(&PackPlan)`：从当前装配计划生成记录。
- `merge_with_plan(&PackPlan)`：更新活跃包版本，同时原样保留未装配休眠包的版本记录。
- `verify_against(&PackPlan, MissingPackPolicy) -> Result<Vec<String>, PackError>`：
  - 若存档包当前已装配，且存档版本严格高于当前版本（`(saved.major, saved.minor, saved.patch) > (installed.major, installed.minor, installed.patch)`），返回 `SavedPackTooNew`，拒绝降级读档。
  - 若存档包当前未装配：
    - `MissingPackPolicy::KeepDormant`：允许加载并返回按字典序排列的休眠包标识列表，配合 `LoadReport::kept_domains` 与 `NameRemap` 保留旧数据。
    - `MissingPackPolicy::Refuse`：返回 `MissingRequiredPack`，拒绝加载。
- `encode(&mut Writer)` / `decode(&mut Reader<'_>)`：复用 `mw_save` 字节编解码器，便于后续嵌入运行时元数据（不单独引入新依赖或序列化框架）。

## 底座稳定接口白名单

玩法包接线模块（`mw-mod-*`）只应依赖 `mw-runtime` 根部公开的稳定接口（不直接依赖 `mw-save`、`mw-migrate`、`mw-telemetry` 或底座内部子模块）：

| 分类 | 允许依赖的公开项 |
| --- | --- |
| 装配与清单 | `Module`、`ModuleSet`、`Builder`、`BuildError`、`WorldConfig`、`SemVer`、`PackDep`、`PackManifest`、`PackPlan`、`PackError`、`MissingPackPolicy`、`SavedPacks`、`resolve_packs` |
| 运行与调度 | `World`、`StepReport`、`RunError`、`System`、`Stage`、`Wake`、`Context`、`SteadyContext`、`SteadySpan` |
| 命令与事件 | `RawCmd`、`Receipt`、`CommandError`、`BlockPlaced`、`BlockRemoved`、`ChunkLoaded`、`ChunkUnloaded` |
| 标识与重映射 | `Handle`、`Registry`、`RegistryBuilder`、`RegistryError`、`NameTable`、`NameRemap`、`valid_id` |
| 存储与报告 | `StateStore`、`Persist`、`Writer`、`Reader`、`StoreError`、`MemoryStore`、`LoadReport`、`SaveError` |

边界约束继续由 `tools/check_structure.py` 与 `tools/foundation_rules.py` 自动检查：

- `mw-runtime` 不得依赖任何玩法包、规则库或图形库。
- `mw-mod-*` 不得引用其他 `mw-mod-*`，也不得绕过 `mw-runtime` 直接依赖 `mw-save`、`mw-migrate`、`mw-telemetry`。
- 源码文件保持 ≤ 300 行、≤ 24 KiB，且 `mw-runtime` 强制 `#![deny(missing_docs)]` 与 `#![forbid(unsafe_code)]`。

## 空玩法包验收流程

对应[决策 0007](../../decisions/0007-platform-and-dlc.md)中的“空玩法包能被加载和卸载”，测试 `crates/mw-runtime/tests/pack_manifest.rs` 覆盖完整生命周期：

1. 使用 `resolve_packs` 解析空玩法包清单并验证计划。
2. 构建包含空玩法包系统的 `ModuleSet`，推进并存档（同时保存 `SavedPacks` 编码）。
3. 卸载该玩法包（仅用空 `ModuleSet` 构建世界），校验 `verify_against(..., Refuse)` 报错、`verify_against(..., KeepDormant)` 返回该包为休眠；读档后确认其域进入 `LoadReport::kept_domains`；再存档并通过 `merge_with_plan` 保留休眠包记录。
4. 重新安装该玩法包并读档，确认 `kept_domains` 为空且原有状态与版本记录完整恢复。

## 落地记录

1. **基础 PR（#983）**：清单类型、确定性解析、`SavedPacks` 编解码与校验、设计文档及空玩法包验收测试。
2. **后续 A**：已将 `SavedPacks` 写入 `persist/codec.rs` 运行时元数据 v3（兼容读取 v1/v2），并在 `World::load_with_policy` 集成 `MissingPackPolicy` 与 `LoadReport::dormant_packs`。
3. **后续 B**：已扩展 `valid_id_with_namespaces` 与 `RegistryBuilder::allow_namespace` / `allow_plan`，并与 `ModuleSet::with_pack_plan` 联动校验。
4. **后续 C**：已为全部 27 个 `mw-mod-*` 导出 `pub const MANIFEST: mw_runtime::PackManifest`，新增 `tools/check_packs.py`（及单元测试）并接入命名与结构 CI 检查。
