# 开发约定

权威来源是 [CONTRIBUTING.md](../../CONTRIBUTING.md)、[AGENTS.md](../../AGENTS.md)、[docs/guides/collaboration.md](../guides/collaboration.md)。本篇是浓缩版，冲突时以那几份为准。

## 流程

1. **先有 Issue**：一个可独立验收的改动对应一个 Issue，写明所属阶段、改善的玩家体验、验收方法和范围外事项。改变核心玩法、扩展边界、平台优先级、验收标准时，单开决策任务，写出取舍和可复现证据，取得维护者确认后才改。
2. **分支名**：`<类型>/<Issue 号>-<简短主题>`，类型可用 `feat`、`fix`、`test`、`docs`、`refactor`、`chore`，例如 `feat/12-order-replay`。从最新 `main` 建；共享分支只追加提交，不强推。
3. **PR**：目标分支 `main`；完整交付正文单独一行 `Closes #N`，部分交付用 `Refs #N` 并写明剩余范围；写清实际行为、验证命令与结果、已知限制、未覆盖部分。
4. **评审**：实现方与评审方分开。评审方记录所查提交 SHA、复现操作与阻塞项；对预期数据的修改必须有独立推导，不能从被测实现直接覆盖期望值。
5. **合并**：Squash 合入 main。main 的规则集只禁止删除与强推，没有必需检查，所以“CI 绿”靠人和流程把关。
6. **交接给外部实现方**：开交接 Issue，正文写公开接口、验收样例、“不许碰”的范围与 CI 要求；外部实现方交付无图形规则库，**接线（方块、物品、界面、存档、`mw-play`）由本方做**；新包的 `lib.rs` 必须写 `#![warn(missing_docs)]`、每个公开项带 `///`、每个源文件顶部带 `//!`。

## 模块边界规则（硬规则，CI 强制）

- 每个包有明确的公开接口和文档，依赖方向单一，**不跨模块直接改别人的内部实现**，跨模块只走 trait 或公开类型。零依赖的规则库可以单独交给别人开发。
- `CONTRIBUTING.md` 里有“允许直接引用的项目模块”表，`tools/check_structure.py` 对照真实包名、目录、工作区、入口路径和直接依赖类型（含条件依赖、可选项、重命名与锁文件里的间接依赖）检查。新增包或直接依赖时，**同一个 PR** 里更新这张表和 `ARCHITECTURE.md`，补测试。
- 图形、窗口、音频、桌面资源只能由客户端引入；模拟层与规则库不得依赖它们。
- 客户端工作区（`client/`）与网络工作区（`network/`）独立，根工作区不引入它们的依赖。
- 每个手写源文件**最多 300 行、24 KiB**（空行、注释和测试都计入；说明文档、验收数据、依赖锁不计）。接近上限时按职责拆分。
- 工业模拟只依赖游戏时间，相同输入在不同更新频率、线程数、推进方式下状态一致；整数计量，不用浮点速率。
- 文档欠账：`tools/check_structure.py` 里 `DOC_DEBT` 名单内的包暂时允许 `allow(missing_docs)`，补完改为 `warn` 并从名单删除；名单外的包不得绕过（Issue #556）。

## 命名规则

项目独立命名：文案、素材、示例、分支、提交、Issue、PR、评论、发布材料里**不得出现第三方游戏名、品牌名、商标、项目链接、对比式宣传，也不暗示授权、隶属、合作或背书**，连“否认关联”的声明也算。设计文档里写“参考机制”时只写机制，不写来源名。检查脚本 `tools/check_names.py` 只保存规范化长度与摘要，不保存词本身；提交前运行：

```bash
python3 -B tools/check_names.py          # 检查文本
python3 -B tools/check_structure.py      # 模块边界、文件规模、文档欠账
python3 -B -m unittest discover -s tools # 工具自己的测试
```

注意：命名检查也会拦某些工具名（例如不能在 PR 正文里写署名行，交接 Issue 里用“实现方 / 接手方”指代外部实现者）。

## CI 在什么时候跑什么

| 变更 | 执行 |
| --- | --- |
| 每个 PR 和 main 推送 | 命名与结构检查、工具测试（“命名与结构”） |
| 改了 `Cargo.*`、`crates/`、`apps/`、`fixtures/` 等 | “工业回放快检”：`tools/check_simulator.sh`，跑 `mw-simulator` 的 gear-v1 回放 |
| 改了 `network/` | “加密连接快检”：`network/check.sh` |
| 改了 `client/`、`crates/`、`Cargo.*` | “客户端快检”：Linux 上客户端工作区 clippy（`client-check.yml`） |
| 改了 `client/graphics`、`client/src`、音频输出、界面绘制或客户端依赖；其余 `client/`、`crates/` 改动在合入 main 后 | “安卓编译检查”：对渲染、界面、音频和玩法包做安卓目标的类型检查，不打包、不代表能在手机上运行（`android-check.yml`） |
| 推 `v*` 标签或手动 | 全量：四平台回归、“正式发版”（客户端全量测试，打 Windows、Linux、macOS 包，标签触发时发布为正式 Release，`release.yml`） |
| 每天定时（凌晨 2 点） | “滚动测试版”：有新提交就重建 Releases 里的 `nightly` 预发布，供下载试玩 |

纯文档改动跳过编译。

## 本地检查（根工作区）

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json   # 末行 PASS 9 cases, 57 checkpoints, 3 schedules
```

客户端在 `client/` 目录执行同样的前三条，另加 `cargo run --locked -p mw-desktop -- --smoke`（无需图形设备）。客户端工具链固定 Rust 1.92.0，工业与网络工作区仍用 1.85.1。

## 常见坑

- 从仓库根克隆；本仓库使用 SHA-256 对象格式，容器里预建的 SHA-1 空仓库无法 fetch，需要重新 `git clone` 到新目录。
- 改了验收数据（`fixtures/orders/*.json`）必须写明原因并附独立推导。
- 增加方块种类前先看方块编号与状态编码的上限（`mw-world`）。
- 修改世界生成算法等于改旧存档里“未改动区块”的内容，需要经生成器版本号和预设管理。
