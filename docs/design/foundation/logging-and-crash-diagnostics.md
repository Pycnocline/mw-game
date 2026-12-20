# 底座日志与崩溃诊断方案

**状态**：PR 1（底座原语与审计文档，对应 Issue #978）
**复核基线**：`3653bfa`

## 一、背景与分工

当前 `client/`、`apps/`、`crates/mw-runtime` 尚未接入统一的滚动日志文件与 panic 钩子。若发生崩溃或联机/模组组合异常，玩家与排查方难以获取完整现场。

本方案坚持以下分层与分工：

- **与 `mw-telemetry` 日志环的分工**：`LogRing` 仍为内存有界队列，服务实时增量拉取与 `--probe` 探针查询；本 PR 新增的 `LogFilter` 与 `RollingFileLog` 负责把需要持久化的日志按模块前缀过滤并滚动落盘，两者共享 `Level` 与 `LogEntry`，不重复造轮子，也不引入第三方日志依赖。
- **与 `--probe` 探针的分工**：`--probe` 面向本机运行期动态诊断（帧耗时、线程 CPU、最近日志查询）；崩溃报告 `CrashReport` 面向进程异常退出后的离线静态取证，两者共用脱敏后的 `SystemInfo` 摘要。
- **底座边界（决策 0007）**：`mw-telemetry` 保持纯标准库（仅已有 `serde_json`）与跨平台实现，不认识任何玩法包，不引入 `std::os::unix` 与后台线程。

## 二、日志与崩溃报告设计

### 1. 日志过滤与滚动文件（`crates/mw-telemetry/src/file_log.rs`）

- `LogFilter`：由默认 `Level` 与模块前缀覆盖表 `BTreeMap<String, Level>` 组成。
  - `LogFilter::parse(spec)` 解析形如 `"warn,mw_save=debug,mw_network=info"` 的表达式，级别名不区分大小写（复用 `Level::parse`）。
  - `LogFilter::allows(target, level)` 采用最长前缀匹配，无命中时回退至默认级别。
- `RollingFileLog`：按字节上限 `max_bytes` 与备份数量 `max_files` 滚动（`.1`..`.max_files`）。
  - 写入前检查 `size + needed > max_bytes`（`size > 0`），避免单条超长记录触发无限轮转。
  - 轮转前先释放当前文件句柄，并在 `fs::rename` 前执行 `let _ = fs::remove_file(&dst)`，兼容 Windows 覆盖与文件锁语义。
  - 统一使用 LF 换行，并对单条 `LogEntry` 中的 `\n` / `\r` 做转义，保证每条日志占一行。

### 2. 崩溃报告与隐私脱敏（`crates/mw-telemetry/src/crash.rs`）

- **隐私红线**：崩溃报告只记录排查必需的 `version`、`os`、`arch`、`has_seed`（仅布尔值，不记录种子明文）、已挂载模块名列表 `modules`、无个人信息的 `SystemInfo` 摘要、线程名、触发位置、消息与最近日志。
- `redact_user_paths(input)`：将以下用户主目录路径替换为 `<HOME>`，并保留后续子路径：
  - Linux：`/home/<user>`
  - macOS：`/Users/<user>`（`Users` 不区分大小写）
  - Windows：`<drive>:\Users\<user>` 与 `<drive>:/Users/<user>`（盘符与 `Users` 不区分大小写，也兼容混用斜杠）
  - 若前缀后没有有效用户名片段（如仅 `/home/`、`C:\Users\`、`.`、`..`），保持原样。
- `CrashReport::build(...)`：对线程名、位置、消息、硬件摘要字段及每条日志的 `target` 与 `message` 统一执行 `redact_user_paths`。
- `write_crash_file(dir, stamp, report)`：自动创建 `dir`，写入同目录临时文件 `.crash-<stamp>.tmp` 并 `sync_all()`，关闭句柄后移除同名旧文件再重命名为 `crash-<stamp>.txt`。

## 三、`3653bfa` 处 `unwrap` / `expect` 复核与分类

原始统计（含测试）在 4 个目标目录共 89 处（`client/desktop/src` 57、`client/play/src` 22、`crates/mw-save/src` 0、`crates/mw-runtime/src` 10）。剔除测试文件、`tests/` 目录、`#[cfg(test)]` 模块与 `#[test]` 函数后，**非测试代码实际共 27 处**（原 Issue 估计的“约 70 处”混入了大量测试代码；另外 `client/play/src/look_info.rs` 已在 PR #968 修复）：

| 目录 | 非测试 `unwrap` | 非测试 `expect` | 合计 |
| --- | ---: | ---: | ---: |
| `client/desktop/src` | 0 | 0 | 0 |
| `client/play/src` | 0 | 17 | 17 |
| `crates/mw-save/src` | 0 | 0 | 0 |
| `crates/mw-runtime/src` | 3 | 7 | 10 |
| **总计** | **3** | **24** | **27** |

说明：`client/desktop/src/main.rs:95,100` 位于 `#[test]` 函数内，不计入非测试代码。

### 分类口径

- **A 类（已证不变量）**：由同函数或构造期校验严格保证，共 **12 处**（`mw-runtime` 10 处、`client/play` 时钟单调 2 处）。
- **B 类（锁中毒恢复）**：本次 4 个目录非测试代码 **0 处**裸 `lock().unwrap()`；`crates/mw-telemetry/src/hub.rs` 已采用 `unwrap_or_else(|e| e.into_inner())`。
- **C 类（可恢复错误 / 缺少降级，需改为 `Result`/`Option`）**：共 **15 处**，全部为 `client/play/src/` 下对特定玩法模块调用 `.expect("模块已安装")`。

### 明细清单

| 位置 | 形式 | 分类 | 说明 |
| --- | --- | --- | --- |
| `client/play/src/access.rs:25,34` | `expect` | C | 假定 `MACHINE_ID` / `VAULT_ID` 已安装 |
| `client/play/src/conduits_api.rs:38,55,64` | `expect` | C | 假定 `LOGISTICS_ID` 已安装 |
| `client/play/src/containers_api.rs:21,30,40` | `expect` | C | 假定 `LOGISTICS_ID` 已安装 |
| `client/play/src/drop_look.rs:67` | `expect` | C | 假定 `DROPS_ID` 已安装 |
| `client/play/src/game.rs:203` | `expect` | C | 假定 `DROPS_ID` 已安装 |
| `client/play/src/life.rs:219` | `expect` | C | 假定 `LOGISTICS_ID` 已安装 |
| `client/play/src/loose_api.rs:39,49` | `expect` | C | 假定 `DROPS_ID` 已安装 |
| `client/play/src/vault_api.rs:28,44` | `expect` | C | 假定 `VAULT_ID` 已安装 |
| `crates/mw-factory-host/src/industry.rs:65` | `expect` | A（待复核） | 假定游戏时钟只向前推进；若外部可传入回退增量则降为 C |
| `client/play/src/production.rs:154` | `expect` | A | `t.to - t.from` 时钟单调区间推进 |
| `crates/mw-runtime/src/command.rs:116` | `expect` | A | 已检查超出每玩家回执上限，必存在最旧条目 |
| `crates/mw-runtime/src/joint.rs:46,47` | `expect` | A | 注册时已校验主系统与对端 `TypeId` |
| `crates/mw-runtime/src/local.rs:133` | `expect` | A | 遍历已注册钩子对应修订槽位 |
| `crates/mw-runtime/src/module.rs:159` | `unwrap` | A | `id` 取自 `pending` 集合自身键 |
| `crates/mw-runtime/src/schedule.rs:56,80` | `unwrap` | A | `name` / `n` 分别取自 `before` / `nodes` 键集 |
| `crates/mw-runtime/src/sites.rs:197` | `expect` | A | 队列仅包含已安装站点 |
| `crates/mw-runtime/src/sites/shard.rs:21` | `expect` | A | 队列仅包含已安装站点 |
| `crates/mw-runtime/src/world/mod.rs:209` | `expect` | A | 提交前已核对系统和修订 |

## 四、建议拆分的 3 个 PR

1. **PR 1（本 PR）**：在 `mw-telemetry` 落地纯标准库跨平台原语（`LogFilter`、`RollingFileLog`、`redact_user_paths`、`CrashMeta`、`CrashReport`、`write_crash_file`）与单元测试，并提交本审计设计文档。
2. **PR 2（待 #954 合并后）**：在桌面端与无头宿主接入 `RollingFileLog`、安装 `std::panic::set_hook` 写入脱敏 `crash-<stamp>.txt`，并在启动/崩溃提示中给出脱敏后的报告位置；不侵入规则库。
3. **PR 3**：分批将 `client/play/src/` 下 15 处 C 类 `.expect("模块已安装")` 改为返回 `Option` / `Result` 并由界面给出缺失模块提示，同时复核 `industry.rs:65` 是否需对非单调增量返回错误。
