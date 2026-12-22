# CI 约定

工作流放在仓库根的隐藏自动化目录的 workflows 子目录。新增或修改时遵守下面几条，目的是快、稳、缓存不互相挤占。

1. **并发**：每个 PR 触发的工作流都写 `concurrency`，同一 PR 有新提交就取消旧运行；`main` 上不取消，保证每次合入都能写缓存。
2. **环境变量**：Rust 工作流统一 `CARGO_INCREMENTAL: 0`（CI 里增量编译只增加缓存体积）；测试类再加 `CARGO_PROFILE_DEV_DEBUG: line-tables-only`，减少编译和链接时间、缩小缓存。
3. **触发**：耗时超过几分钟的检查只用 `v*` 标签和手动启动触发，不挂 PR 和主干推送。
4. **缓存**：只在 `main` 的 push 上写（`actions/cache/save`），PR 只读（`actions/cache/restore`）。键为 `cargo-系统-任务-版本-Cargo.lock 哈希-提交号`，用前缀回退。每个 PR 分支各存一份数 GB 缓存会挤爆 10GB 配额，反而更慢。改了编译参数或缓存内容时把键里的版本号加一。保存前删除 `target/debug/incremental`。工业回放快检的测试任务还会用 `cargo clean -p` 清理工作区成员，保留外部依赖。新检出的源码会触发重新编译，把数百个测试程序写进缓存只会增加传输和解压耗时。
5. **路径过滤**：只在相关目录变化时触发；工作流文件自己也在过滤列表里。
6. **工具链**：工业与网络工作区在工作流里固定 1.92.0。客户端由 [client/rust-toolchain.toml](../../client/rust-toolchain.toml) 固定 1.92.0，快检、测试和打包进入客户端目录运行。更改版本时同步核对相关工作流。
7. **拆分**：格式/静态检查和测试拆成并行的两个任务，各自有缓存。
8. **动作固定提交号**：第三方动作都用完整提交号，不用标签。
9. **命名检查**：工作流里只允许 `${{ … }}` 内引用令牌、提交号、分支引用、工作流名、事件名、运行号，以及 `$XXXX_YYYY` 变量；`if:` 条件也要写成 `${{ … }}` 形式。见 `tools/check_names.py`。
10. **本地先跑**：`bash tools/check_simulator.sh <目标> lint|test`、`python3 -B -m unittest discover -s tools`、`python3 -B tools/check_names.py`。
11. **慢测试**：单个测试二进制超过约 10 秒时，先给被测的包在根 `Cargo.toml` 的 `[profile.dev.package.*]` 开 `opt-level = 1`（世界生成相关三个包已开，相关测试约快 3 倍），再考虑拆分测试。
