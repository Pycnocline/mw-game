# 四平台开服诊断与发版验收报告（`#1023`）

## 摘要

本轮改动为独立服务端 `mw-network` 补齐了滚动日志与崩溃报告脱敏诊断、跨平台优雅停机（Unix `SIGTERM` 与通用 `--stop-file <PATH>`）、自包含演示目录生成命令 `init-demo <DIR>` 与黑盒端到端验收脚本 [verify_server.sh](../../tools/verify_server.sh)，并把服务端编译、黑盒验收、产物打包与桌面端 `--smoke` 日志检查接入滚动测试版和正式发版工作流。

## 变更范围

- 诊断会话与脱敏报告：
  - [network/Cargo.toml](../../network/Cargo.toml) 直接引入 `mw-telemetry`，同步更新 [wiring_rules.py](../../tools/wiring_rules.py) 与 [CONTRIBUTING.md](../../CONTRIBUTING.md)。
  - 新增 [network/src/diag.rs](../../network/src/diag.rs)，读取 `MW_LOG_DIR`（缺省落入临时目录 `mw-network`），输出滚动日志 `logs/server.log` 与崩溃目录 `crashes/`，安装全局 panic 钩子并对用户目录做 `<HOME>` 脱敏；内含子进程 panic 原子落盘与脱敏单测。
  - 更新 [client/desktop/src/diag.rs](../../client/desktop/src/diag.rs) 与 [client/desktop/src/main.rs](../../client/desktop/src/main.rs)，移除 `#[allow(dead_code)]`，在启动与 `--smoke` 结束时写入 `logs/game.log`。
- 优雅停机与演示夹具：
  - 新增 [network/src/demo.rs](../../network/src/demo.rs)，实现 `mw-network init-demo <DIR>`，一次生成最小可用的 `save/`、`id/`（自签证书）、`ticket`、`access`、`names`，仅输出 `DEMO SPKI-SHA256 <pin>`，不泄露票据内容。
  - 更新 [network/src/live_cli.rs](../../network/src/live_cli.rs) 与 [network/src/main.rs](../../network/src/main.rs)，支持任意位置解析 `--stop-file <PATH>`（每 50ms 轮询，零额外依赖）以及 Unix `SIGTERM` 与 Ctrl+C，退出前取消 ticker 并执行安全边界存档 `save_at_boundary`。
- 端到端与发版自动化：
  - 新增 [network/tests/live_e2e.rs](../../network/tests/live_e2e.rs)，覆盖 `init-demo`、QUIC/TCP 探测、错指纹拒绝、`scene`、`place` 跨协议与跨重启幂等、`--stop-file` 与 Unix `SIGTERM` 优雅退出、`logs/server.log` 完整性检查及无崩溃报告断言。
  - 新增 [verify_server.sh](../../tools/verify_server.sh)（可执行 LF 脚本），接入 [network/check.sh](../../network/check.sh)。
  - 更新滚动测试版与正式发版工作流：加入 `network` 变更检测、编译发布版 `mw-network`（macOS 做双架构 `lipo` 合并与 ad-hoc `codesign`）、运行 `tools/verify_server.sh`、检验 `MW_SAVE_DIR=<tmp> "$exe" --smoke` 生成非空 `logs/game.log` 且 `crashes/` 为空、在压缩包内附带 `mw-network` / `mw-network.exe`；正式发版新增 `debian:13` 容器服务端验收任务 `debian-server`，作为 `publish` 的前置门禁。
  - 更新 [README-测试版.txt](../../tools/nightly/README-测试版.txt) 与 [README-正式版.txt](../../tools/release/README-正式版.txt)，补充 `mw-network` 用法与日志/崩溃报告位置。

## 四平台验收矩阵

| 平台 | 运行环境 | 服务端构建与验收 | 桌面端构建与冒烟日志 | 打包产物 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P0 · `debian:13` · x86-64 | 容器 `debian:13` | `bash network/check.sh x86_64-unknown-linux-gnu` + 发布版 `verify_server.sh`（作为 `publish` 前置门禁） | 不在此无桌面容器构建 | 门禁任务，不额外上传资产 | 已接入工作流，待标签/手动触发云端实测 |
| P0 · `ubuntu-24.04` · x86-64 | `ubuntu-24.04` | 发布版 `mw-network` + `verify_server.sh` | `MW_SAVE_DIR=<tmp> mw-game --smoke` + 非空 `logs/game.log` + 空 `crashes/` | `mw-game`、`mw-network`、`mw-mcp` (`.tar.gz`) | 服务端本地已实测通过；桌面端因本地缺 `libasound2-dev` 待云端实测 |
| P1 · `macos-15` · universal | `macos-15`（`aarch64` + `x86_64`） | 双架构编译 `lipo` 合并 + ad-hoc `codesign` + `verify_server.sh` | 双架构合并签名 + `MW_SAVE_DIR=<tmp> mw-game --smoke` + 日志检查 | `mw-game`、`mw-network`、`mw-mcp` (`.zip`) | 已接入工作流，待云端实测 |
| P1 · `windows-2025` · x86-64 | `windows-2025` | 发布版 `mw-network.exe` + `verify_server.sh`（`--stop-file` 停机） | `MW_SAVE_DIR=<tmp> mw-game.exe --smoke` + 日志检查 | `mw-game.exe`、`mw-network.exe`、`mw-mcp.exe` (`.zip`) | 已接入工作流，待云端实测 |

## 本地 Linux 实测输出

环境：`x86_64-unknown-linux-gnu`，`rustc 1.100.0 (0ef1bc386 2026-11-09)`，`CARGO_BUILD_JOBS=3`。注意工作流固定 MSRV `1.85.1`，全部改动均未使用 let-chains 或 `.is_multiple_of(...)`。

1. `cargo fmt --manifest-path network/Cargo.toml --all -- --check` 与 `cargo fmt --manifest-path client/Cargo.toml --all -- --check`：均通过（退出码 0）。
2. 仓库静态与工具检查：
   - `python3 -B tools/check_structure.py`：`已检查 1824 个源文件和 3 个工作区的模块边界。`
   - `python3 -B tools/check_names.py`：`已检查文本，未命中现有命名规则。`
   - `python3 -B tools/check_doc_links.py`：`文档链接全部有效`
   - `python3 -B -m unittest discover -s tools`：`Ran 80 tests in 0.104s — OK (skipped=1)`
3. `CARGO_BUILD_JOBS=3 bash network/check.sh`（含 `fmt`、`clippy -D warnings`、`cargo test --locked` 与调试版 `verify_server.sh`）：
   - `mw-network` 单元测试：`2 passed`（含 `diag::tests::crash_report_writes_atomically_with_home_redaction`）
   - 库单元测试：`9 passed`
   - 集成测试：`actor_sync` `2 passed`、`live_authority` `2 passed`、`live_e2e` `2 passed`、`loopback` `7 passed`、`player_scene` `3 passed`、`save_consistency` `3 passed`、`scene_cli` `3 passed`、`sync` `2 passed`
   - 调试版黑盒验收：`OK verify_server.sh pin=15a3713847868efa3512f9aadabc1d0a866ef119c86bbfd9324ae10342b4a28b`
4. 发布版黑盒验收：
   - `CARGO_BUILD_JOBS=3 cargo build --release --locked --manifest-path network/Cargo.toml --offline`：`Finished release profile [optimized] target(s) in 54.17s`
   - `bash tools/verify_server.sh network/target/release/mw-network`：`OK verify_server.sh pin=6c1d24b51f5f24e82b50c60cce3f455bbb78686ba03a934f53927e081b936765`

## 人工 GPU / GUI / 音频复核清单

自动冒烟与黑盒脚本仅验证无界面路径，发版前需在实机上逐项确认：

- [ ] Linux（`ubuntu-24.04` / Vulkan 驱动）：解压后直接运行 `./mw-game`，进入标题菜单、新建世界并正常渲染首帧，确认 `logs/game.log` 持续写入且无异常报错。
- [ ] macOS（Apple 芯片及 Intel）：确认通用二进制可绕过本地拦截提示正常打开，窗口缩放、键鼠捕获与 Metal 渲染正常。
- [ ] Windows（`windows-2025` / 桌面实机）：双击 `mw-game.exe` 无额外控制台闪现，输入法切换、全屏切换与存档读写正常。
- [ ] 三平台音效：挖掘、放置与界面反馈音量正常，无爆音或设备初始化崩溃；无声卡环境下可静默降级。
- [ ] 三平台 `--compat` 与 `--high` 画质档位启动正常，`F6` 探针曲线与 `mw-mcp` 连接正常。
- [ ] 实机解压后运行同目录 `mw-network`（`init-demo` + `live --stop-file`），确认端口监听、防火墙提示与跨平台优雅停机退出码为 0。
