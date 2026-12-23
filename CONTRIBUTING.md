# mw-game 协作约定

通过 Issue 说明目标和验收条件，用 PR 展示改动与评审结果。所有参与者都遵循同一流程。

## 独立命名

游戏、界面、美术、示例、说明、分支和提交、任务、评审及发布材料只使用自有名称和通用功能描述。不要引入第三方游戏名、品牌名、商标、项目链接、对比式宣传或暗示授权、隶属、合作与背书的表述。示例和否认关联的声明也遵守这条规则。

用“实现方”和“评审方”标明分工。发布前检查标题、正文、截图和链接。开发协作中允许工具自动署名和提交共同作者信息。保留真实作者和评审来源，不冒充他人。依赖锁、构建命令、运行目标、工具固定入口和必须保留的许可署名只承担技术与归属记录用途，不用作产品文案。

## 1. 确定任务

- 先查看已有 Issue 和 PR。如果仓库中已有愿景、阶段路线和架构文档，开工前阅读相关部分及决策记录。
- 一个可独立验收的改动对应一个 Issue。写明所属阶段、改善或保护的玩家体验、验收方法和范围外事项。
- 约定实现方、评审方、写入范围和分支。交接时沿用已有分支和 PR。并行开发使用独立目录，共用接口先确定样例。新包的 `lib.rs` 必须写 `#![warn(missing_docs)]`，每个公开项带 `///`，每个源文件顶部带 `//!`，交接 Issue 的验收里要写明。`tools/package_rules.py` 里的文档欠账清单只收已有的包，新包不得 `allow(missing_docs)`。
- 改变核心玩法、本体与扩展边界、持续生产语义、平台优先级或验收标准时，单开决策任务。写出取舍和可复现证据，取得维护者确认后同步修订路线与测试。

## 2. 提交与评审

从最新 `main` 建立 `<类型>/<Issue 号>-<简短主题>` 分支，例如 `feat/12-order-replay`。类型可用 `feat`、`fix`、`test`、`docs`、`refactor`、`chore`。标题描述可观察的变化。共享分支追加提交，不强推，不提交凭据、本机配置或构建产物。

PR 以 `main` 为目标。完整交付在正文单独写一行 `Closes #12`，部分交付使用 `Refs #12` 并说明剩余范围。提供实际行为、验证命令与结果、已知限制和未覆盖的部分。

评审方按验收条件独立复核，记录所查提交 SHA、复现操作和阻塞项。共用账号时留下带角色的文字评审，不作为独立账号批准。先复核命名与可能引起关联误解的标识，再核对实际行为。对预期数据的修改需有独立推导。

## 3. 合并前的验证

### 代码规模与依赖

每个手写源文件最多 **300 行、24 KiB**。空行、注释与测试也计入，换行统一按 LF 计算。检查覆盖程序、脚本、界面、着色器和构建配置。说明文档、验收数据、依赖锁和工作区构建目录不占用源码额度。接近上限时，按职责分离状态推进、只读查询、存档或测试，保留最小的公共接口。

从仓库根目录执行，使用 Python 3.11 或更新版本及本机工具链离线读取清单与依赖锁，无需下载依赖或启动图形环境。

```bash
python3 -B tools/check_structure.py
python3 -B -m unittest discover -s tools
```

[结构检查](tools/check_structure.py)依据真实包名、目录、工作区、入口路径和直接依赖类型检查[模块分工](ARCHITECTURE.md)。条件依赖、可选项和重命名也要检查。新增模块、外部库或跨模块调用时，在同一 PR 说明用途、在 `tools/crate_rules.py`（`crates/` 下的包）、`tools/wiring_rules.py`（接线与宿主）或 `tools/package_rules.py`（应用与客户端）登记并补测试。

按[接入清单](docs/standards/checklist.md)核对 `底座 ← 接线模块 → 规则库`。规则库不得直接或间接依赖底座或接线模块。接线模块不能经其他包引用同层模块或宿主，只能直接引用底座、本线规则库及允许的外部库。底座只允许直接引用 `mw-coord`、`mw-save`、`mw-migrate`、可选 `mw-telemetry` 与允许的外部库。**编排层**（目前只有 `mw-actions`）是例外：它位于接线模块之上，可依赖 `mw-runtime`、`mw-mod-*` 域包与依赖表允许的规则库，但不得引用宿主、客户端或图形；接线模块与规则库不得反向引用编排层，各 `mw-mod-*` 之间仍禁止互引。锁文件遇到同名包时按版本、来源区分，避免把另一版本的依赖算进来。

规则库正式代码禁用 `std::thread::spawn`、`Instant::now`、`SystemTime::now`。静态检查识别单文件内的常见路径和显式导入别名，跳过集成测试目录及明确标注 `#[test]` 或 `#[cfg(test)]` 的项。`mw-bench`、`mw-telemetry` 和 `mw-trace` 可读取墙钟做测量。评审还需核对宏展开、跨文件重导出、作用域线程和线程池，确保规则只使用游戏时间及宿主分配的线程预算。

| 模块 | 允许直接引用的项目模块 |
| --- | --- |
| `mw-core` | 无 |
| `mw-settle` | 无 |
| `mw-accounts` | 无（外部库 `aws-lc-rs`） |
| `mw-relay` | 无（外部库 `aws-lc-rs`） |
| `mw-portmap` | 无 |
| `mw-genome` | 无 |
| `mw-power` | 无，仅测试可引用 `mw-content` |
| `mw-bridge` | 无 |
| `mw-power-opt` | `mw-power` |
| `mw-magic` | `mw-power`，仅测试可引用 `mw-content` 与 `serde_json` |
| `mw-reactor` | 无，仅测试可引用 `mw-content` |
| `mw-structure` | `mw-world`，仅测试可引用 `mw-content` |
| `mw-enclosure` | `mw-world` |
| `mw-plant-hall` | `mw-enclosure`、`mw-world` |
| `mw-plant-line` | `mw-coord`、`mw-machine` |
| `mw-zone` | 无 |
| `mw-ring` | 无 |
| `mw-motion` | 无 |
| `mw-physics` | `mw-motion`、`mw-ring`、`mw-space` |
| `mw-space` | `mw-motion`、`mw-ring` |
| `mw-space-store` | `mw-save`、`mw-world` |
| `mw-vehicle` | `mw-motion`、`mw-physics`、第三方 `rapier3d` |
| `mw-vehicle-plan` | 无 |
| `mw-fleet` | `mw-motion`、`mw-physics`、`mw-save`、`mw-space-store`、`mw-vehicle`、`mw-vehicle-plan`、`mw-world` |
| `mw-forge-ring` | `mw-motion`、`mw-ring`、`mw-space-store`、`mw-space-walk`、`mw-structure`、`mw-world` |
| `mw-space-walk` | `glam`、`mw-motion`、`mw-physics`、`mw-player`、`mw-ring`、`mw-space`、`mw-space-store`、`mw-world` |
| `mw-rack` | 无 |
| `mw-rack-site` | `mw-rack`、`mw-world` |
| `mw-oredist` | `mw-worldgen`、`mw-fluidfield` |
| `mw-machine` | `mw-power`、`mw-world`、`mw-logistics`、`mw-save`、`mw-payload`、`mw-core`、`mw-items`、`mw-sandbox`，仅测试可引用 `mw-industry`、`mw-player` |
| `mw-thermal` | 无，仅测试可引用 `mw-content` |
| `mw-industry` | `mw-core` |
| `mw-crops` | `mw-coord`、`mw-genome` |
| `mw-steward` | 无 |
| `mw-filter` | 无 |
| `mw-signal` | `mw-coord` |
| `mw-casting` | `mw-coord`、`mw-save` |
| `mw-circuit` | `mw-sandbox`、`mw-save`、`mw-signal`、`mw-world` |
| `mw-program` | `mw-filter` |
| `mw-controller` | `mw-filter`、`mw-logistics`、`mw-program`、`mw-world` |
| `mw-script` | `mw-filter`、第三方 `mlua`（内含 Luau） |
| `mw-logistics` | `mw-coord`、`mw-world`、`mw-power`、`mw-payload` |
| `mw-pathfind` | `mw-coord`，仅测试可引用 `mw-logistics` |
| `mw-vault` | `mw-coord`、`mw-world`、`mw-worldgen`、`mw-items`、`serde_json`、`mw-zone` |
| `mw-culture` | `mw-genome` |
| `mw-console` | 无 |
| `mw-endgame` | `mw-coord`，仅测试可引用 `mw-content` 与 `serde_json` |
| `mw-gates` | 无 |
| `mw-endgame-grid` | `mw-coord`、`mw-endgame`、`mw-power` |
| `mw-vault-site` | `mw-vault`、`mw-world` |
| `mw-survey` | `mw-coord`、`mw-save` |
| `mw-husbandry` | `mw-genome` |
| `mw-console-series` | 无 |
| `mw-items` | `mw-coord`、`mw-enchant`、`mw-payload` |
| `mw-sandbox` | `mw-items`、`mw-world` |
| `mw-board` | 无 |
| `mw-diet` | 无 |
| `mw-enchant` | 无 |
| `mw-gear` | `mw-coord` |
| `mw-research` | 无 |
| `mw-keymap` | 无 |
| `mw-lab` | 无 |
| `mw-lab-occlusion` | `mw-graphics`、`wgpu`、`bytemuck` |
| `mw-horizon` | `mw-graphics`、`wgpu`、`bytemuck` |
| `mw-radiance` | `mw-graphics`、`wgpu`、`bytemuck` |
| `mw-blastfx` | `mw-graphics`、`wgpu`、`bytemuck`、`glam` |
| `mw-lab-reconstruction` | 离屏工具，使用 `mw-graphics`、`mw-scene`、`mw-world`、`glam`、`half`、`serde_json`。桌面端仅在 `reconstruction` 下引用它 |
| `mw-ui` | `mw-filter`、`mw-core`、`mw-items`、`mw-keymap`，仅测试可引用 `mw-sandbox` |
| `mw-rites` | 无 |
| `mw-world` | 无 |
| `mw-chronicle` | `mw-coord` |
| `mw-wire` | `mw-world` |
| `mw-fluidfield` | `mw-save` |
| `mw-gridstore` | `mw-coord` |
| `mw-worldgen` | `mw-world`、`mw-fluidfield` |
| `mw-ruins` | `mw-world`、`mw-worldgen` |
| `mw-sites` | `mw-world`、`mw-worldgen` |
| `mw-expedition` | `mw-world`、`mw-worldgen` |
| `mw-save` | `mw-world`；测试另用 `mw-worldgen` |
| `mw-console-auth` | 无 |
| `mw-migrate` | `mw-save`，仅测试可引用 `mw-world` |
| `mw-content` | `mw-machine`、`mw-sandbox`、`mw-vault`、`mw-items`、`mw-world`、`mw-power` |
| `mw-claims` | `mw-world` |
| `mw-machine-ui` | `mw-machine`、`mw-logistics`、`mw-items`、`mw-ui`，仅测试可引用 `mw-power` 和 `mw-sandbox` |
| `mw-combat` | `mw-coord` |
| `mw-telemetry` | `mw-coord`、`mw-trace` |
| `mw-trace` | 无 |
| `mw-trace-model` | `mw-trace` |
| `mw-crashdump` | 无（外部库 `minidump-writer`，Linux 另用 `libc`） |
| `mw-console-alerts` | 无 |
| `mw-bench` | `mw-core` |
| `mw-mcp` | `mw-telemetry` |
| `mw-wear` | 无 |
| `mw-simulator` | `mw-core`、`mw-industry` |
| `mw-session` | 无 |
| `mw-journal` | 无（只用 `std`） |
| `mw-player-store` | `mw-coord`、`mw-items`、`mw-save`、`mw-session`，仅测试可引用 `mw-world` |
| `mw-demo` | `mw-machine` |
| `mw-economy` | 无 |
| `mw-coord` | 无 |
| `mw-world` | `mw-coord` |
| `mw-save` | `mw-coord`、`mw-world` |
| `mw-runtime` | `mw-coord`、`mw-save`、`mw-migrate`、可选 `mw-telemetry` |
| `mw-actions` | `mw-player`、`mw-runtime`、`glam`、`mw-enchant`、`mw-items`、`mw-world`、`mw-sandbox`、`mw-mod-player`、`mw-mod-terrain`、`mw-mod-containers`、`mw-mod-drops`、`mw-mod-vitals`、`mw-mod-diet`、`mw-mod-environment`；其余域包随后续波次加入 |
| `mw-mod-blocks` | `mw-items`、`mw-runtime`、`mw-world` |
| `mw-mod-waypoints` | `mw-items`、`mw-runtime` |
| `mw-mod-camera` | `mw-runtime` |
| `mw-mod-expedition` | `mw-expedition`、`mw-runtime` |
| `mw-camera` | `mw-coord`（只用 `std`） |
| `mw-command` | `mw-coord`、`glam` |
| `mw-crew` | `mw-coord`、`glam`、`mw-command`、`mw-pathfind` |
| `mw-construct` | `mw-structure`、`mw-world` |
| `mw-mod-power` | `mw-content`、`mw-items`、`mw-machine`、`mw-power`、`mw-power-opt`、`mw-runtime`、`mw-world` |
| `mw-mod-structure` | `mw-runtime`、`mw-structure`、`mw-world`、`mw-content` |
| `mw-mod-machine` | `mw-content`、`mw-items`、`mw-machine`、`mw-power`、`mw-power-opt`、`mw-runtime`、`mw-structure`、`mw-world` |
| `mw-mod-settle` | `mw-runtime`、`mw-settle` |
| `mw-mod-logistics` | `mw-logistics`、`mw-machine`、`mw-pathfind`、`mw-power`、`mw-runtime`、`mw-world` |
| `mw-mod-fluidfield` | `mw-fluidfield`、`mw-machine`、`mw-runtime`、`mw-world`、`mw-worldgen` |
| `mw-drops` | `mw-coord`、`mw-physics` |
| `mw-mod-drops` | `mw-runtime`、`mw-drops`、`mw-items` |
| `mw-mod-player` | `mw-runtime`、`mw-items` |
| `mw-mod-actors` | `mw-runtime` |
| `mw-mod-vault` | `mw-runtime`、`mw-vault`、`mw-vault-site`、`mw-world`、`mw-zone` |
| `mw-mod-thermal` | `mw-runtime`、`mw-thermal` |
| `mw-mod-plant` | `mw-enclosure`、`mw-machine`、`mw-plant-hall`、`mw-plant-line`、`mw-power`、`mw-runtime`、`mw-world` |
| `mw-factory-host`（控制器接线） | `mw-controller`（控制器的运行与存档）、`mw-program`（程序的解析与回显） |
| `mw-mod-powerplant` | `mw-machine`、`mw-power`、`mw-reactor`、`mw-structure`、`mw-thermal`、`mw-world`；不依赖 `mw-runtime`，由编排层 `mw-factory-host` 驱动 |
| `mw-mod-gridstore` | `mw-runtime`、`mw-gridstore` |
| `mw-mod-research` | `mw-runtime`、`mw-research` |
| `mw-mod-diet` | `mw-runtime`、`mw-diet` |
| `mw-mod-gear` | `mw-runtime`、`mw-gear`、`mw-wear` |
| `mw-mod-containers` | `mw-runtime`、`mw-items`、`mw-logistics`（手动弃置与容器锁规则） |
| `mw-mod-vitals` | `mw-runtime`、`mw-vitals` |
| `mw-mod-economy` | `mw-runtime`、`mw-economy`；`host` 模块给单机与服务端共用精英奖励袋账本（无新依赖） |
| `mw-mod-terrain` | `mw-runtime`、`mw-sandbox`、`mw-world` |
| `mw-mod-blast` | `mw-runtime`、`mw-world` |
| `mw-mod-physics` | `mw-runtime`、`mw-world` |
| `mw-mod-environment` | `mw-runtime`、`mw-world` |
| `mw-mod-automation` | `mw-pathfind`、`mw-runtime`、`mw-steward` |
| `mw-mod-chronicle` | `mw-bridge`、`mw-chronicle`、`mw-runtime` |
| `mw-mod-claims` | `mw-claims`、`mw-runtime`、`mw-world` |
| `mw-mod-combat` | `mw-combat`、`mw-runtime` |
| `mw-mod-culture` | `mw-culture`、`mw-genome`、`mw-runtime` |
| `mw-mod-endgame` | `mw-endgame`、`mw-endgame-grid`、`mw-power`、`mw-runtime` |
| `mw-mod-farm` | `mw-crops`、`mw-genome`、`mw-runtime`、`mw-world`、`mw-worldgen` |
| `mw-mod-gates` | `mw-gates`、`mw-runtime` |
| `mw-mod-husbandry` | `mw-genome`、`mw-husbandry`、`mw-runtime`、`mw-world` |
| `mw-mod-magic` | `mw-magic`、`mw-rites`、`mw-runtime` |
| `mw-mod-reactor` | `mw-reactor`、`mw-runtime` |
| `mw-mod-survey` | `mw-runtime`、`mw-survey` |
| `mw-mod-worldext` | `mw-oredist`、`mw-ruins`、`mw-runtime`、`mw-world`、`mw-worldgen`、`mw-machine`、`mw-vault` |
| `mw-headless` | `mw-bench`、`mw-content`、`mw-fluidfield`、`mw-machine`、`mw-migrate`、`mw-packs`、`mw-mod-automation`、`mw-mod-chronicle`、`mw-mod-claims`、`mw-mod-combat`、`mw-mod-culture`、`mw-mod-diet`、`mw-mod-drops`、`mw-mod-economy`、`mw-mod-endgame`、`mw-mod-farm`、`mw-mod-fluidfield`、`mw-mod-gates`、`mw-mod-gear`、`mw-mod-gridstore`、`mw-mod-husbandry`、`mw-mod-logistics`、`mw-mod-machine`、`mw-mod-magic`、`mw-mod-power`、`mw-mod-reactor`、`mw-mod-research`、`mw-mod-settle`、`mw-mod-structure`、`mw-mod-survey`、`mw-mod-thermal`、`mw-mod-vault`、`mw-mod-waypoints`、`mw-mod-worldext`、`mw-power`、`mw-runtime`、`mw-save`、`mw-survey`、`mw-telemetry`、`mw-crashdump`、`mw-world`、`mw-worldgen`、`rayon`、`serde_json` |
| `mw-relayd` | `mw-relay` |
| `mw-pack-host` | `mw-runtime`，位于 `apps/`，供单机和开服共用存档记录键与世界配置分组（包清单由 `mw-packs` 注册表生成） |
| `mw-network` | `anyhow`、`aws-lc-rs`、`mw-accounts`、`mw-portmap`、`mw-actions`、`mw-command`、`mw-construct`、`mw-crashdump`、`mw-crew`、`mw-items`、`mw-journal`、`mw-mod-actors`、`mw-mod-blast`、`mw-mod-blocks`、`mw-mod-claims`、`mw-mod-containers`、`mw-mod-diet`、`mw-mod-drops`、`mw-mod-economy`、`mw-mod-environment`、`mw-mod-physics`、`mw-mod-player`、`mw-mod-terrain`、`mw-mod-vitals`、`mw-mod-waypoints`、`mw-pack-host`、`mw-packs`、`mw-physics`、`mw-player-store`、`mw-runtime`、`mw-sandbox`、`mw-save`、`mw-sculpt`、`mw-session`、`mw-telemetry`、`mw-transport`、`mw-vehicle-plan`、`mw-wire`、`mw-world`、`mw-worldgen`、`quinn`、`quinn-proto`、`rcgen`、`rustls`、`tempfile`、`tokio`、`tokio-rustls`、`webpki-roots`；默认特性 `farm` 另用 `mw-mod-farm`，默认特性 `husbandry` 另用 `mw-mod-husbandry`，默认特性 `combat` 另用 `mw-mod-combat` |
| `mw-transport` | `mw-coord`、`glam`、`mw-player`（只用 `VoxelView` 与碰撞扫掠），位于 `crates/`，单机与服务端共用 |
| `mw-scene` | `mw-player`（位于根工作区）、`mw-world`，可选 `workshop` 特性另用 `mw-machine`，位于客户端工作区 |
| `mw-player` | `glam`、`mw-physics`、`mw-world`，仅测试可引用 `mw-ring` 与 `mw-space`，位于 `crates/`，客户端与无窗口宿主共用 |
| `mw-chat` | `mw-core`，位于客户端工作区 |
| `mw-map` | `mw-coord`，位于 `crates/`，客户端与服务端共用 |
| `mw-vitals` | 无，位于 `crates/`，客户端与无窗口宿主共用 |
| `mw-audio` | 无，位于客户端工作区 |
| `mw-audio-out` | `mw-audio`、`rodio`，位于客户端工作区；Linux 编译需要 `libasound2-dev` 与 `pkg-config` |
| `mw-landmark` | `glam`、`mw-scene`、`mw-stream`、`mw-world`，位于客户端工作区 |
| `mw-space-mesh` | `glam`、`mw-ring`、`mw-scene`、`mw-space-store`、`mw-world`；出图示例另用 `egui`、`mw-graphics`，位于客户端工作区 |
| `mw-stream` | `mw-trace`、`mw-world`、`mw-scene`；测试另用 `mw-worldgen`，位于客户端工作区 |
| `mw-play` | 底座：`glam`、`mw-actions`、`mw-casting`、`mw-core`、`mw-diet`、`mw-fleet`、`mw-forge-ring`、`mw-items`、`mw-landmark`、`mw-migrate`、`mw-motion`、`mw-ring`、`mw-space`、`mw-space-mesh`、`mw-space-store`、`mw-space-walk`、`mw-mod-blast`、`mw-mod-containers`、`mw-mod-diet`、`mw-mod-drops`、`mw-mod-environment`、`mw-mod-player`、`mw-mod-terrain`、`mw-mod-vitals`、`mw-pack-host`、`mw-physics`、`mw-player`、`mw-runtime`、`mw-sandbox`、`mw-save`、`mw-scene`、`mw-sculpt`、`mw-stream`、`mw-trace`、`mw-vehicle-plan`、`mw-vitals`、`mw-world`、`mw-worldgen`；默认特性 `factory` 另用 `mw-mod-blocks`、`mw-content`、`mw-fluidfield`、`mw-logistics`、`mw-machine`、`mw-mod-fluidfield`、`mw-mod-logistics`、`mw-mod-machine`、`mw-mod-power`、`mw-mod-structure`、`mw-power`；默认特性 `vault`（含 `factory`）另用 `mw-mod-vault`、`mw-vault`、`mw-vault-site`；默认特性 `husbandry` 另用 `mw-mod-husbandry`；默认特性 `farm` 另用 `mw-crops`、`mw-genome`、`mw-mod-farm`；默认特性 `combat` 另用 `mw-combat`、`mw-mod-combat`、`mw-mod-economy` |
| `mw-showcase` | `glam`、`mw-items`、`mw-play`、`mw-player`、`mw-scene`、`mw-stream`、`mw-world`、`mw-worldgen`；只经 `mw-play` 公开接口读写世界，仅示例可引用 `mw-runtime`、`mw-trace-model`，位于客户端工作区 |
| `mw-graphics` | `mw-scene`、`mw-trace`（时间线打点，默认编译为空）、`wgpu`、`egui-wgpu`、`egui`、`bytemuck`、`glam`、`pollster`、`png`、`wgpu-ffx`（时域超分的计算着色器，MIT 许可，只在 `upscale/` 内使用）；仅 macOS 另用 `objc2`、`objc2-foundation`、`objc2-metal`（调用系统自带的超分、锐化与 macOS 26+ 帧插值，只在 `upscale/system/` 与 `framegen/metalfx.rs` 内使用）；macOS 以外另用 `ash`、`libloading`（运行时载入可选的厂商超分库，只在 `upscale/xess` 内使用） |
| `mw-metal` | 并行原生 macOS Metal 后端：`mw-scene`、`mw-trace`、`egui`、`bytemuck`、`glam`、`png`、`raw-window-handle`；仅 macOS 另用 `naga`、`objc2`、`objc2-foundation`、`objc2-metal`、`objc2-quartz-core`、`raw-window-metal`；与 `mw-graphics`、`wgpu` 互不引用，位于客户端工作区 |
| `mw-uipaint` | `mw-keymap`、`mw-ui`、`mw-items`，仅测试可引用 `mw-sandbox`，位于客户端工作区 |
| `mw-inspector` | 引擎调试器窗口：`egui`、`egui-winit`、`glam`、`mw-graphics`、`mw-scene`、`mw-telemetry`、`mw-trace-model`、`serde_json`、`winit`；不得依赖玩法或存档，位于客户端工作区 |
| `mw-local-host` | `anyhow`、`aws-lc-rs`、`mw-migrate`、`mw-net`、`mw-network`、`mw-runtime`、`mw-save`、`mw-world`，仅测试可引用 `tempfile`；不得依赖窗口、画面或玩法界面，位于客户端工作区 |
| `mw-net-glue` | `mw-net`、`mw-network`、`mw-play`（无默认特性）、`mw-world`；只做游戏层与会话层之间的换算，不含状态和界面，位于客户端工作区 |
| `mw-desktop` | 底座：`egui`、`egui-winit`、`glam`、`mw-audio`、`mw-audio-out`、`mw-chat`、`mw-graphics`、`mw-items`、`mw-local-host`、`mw-map`、`mw-mod-waypoints`、`mw-net-glue`、`mw-play`（无默认特性）、`mw-player`、`mw-scene`、`mw-stream`、`mw-telemetry`、`mw-crashdump`、`mw-ui`、`mw-uipaint`、`mw-world`、`serde_json`、`winit`；仅 macOS 另用 `mw-metal`（`--backend=metal` 并行原生 Metal 后端）；可选 `gamepad`（默认开）用 `gilrs`；可选 `factory` 另用 `mw-play/factory`、`mw-machine-ui`；可选 `vault` 含 `factory` 并用 `mw-play/vault`；可选 `claims` 另用 `mw-mod-claims`、`mw-runtime`、`mw-save` |

客户端的场景数据与存档不得依赖窗口、任务框架或图形库。检查器按锁文件检查间接依赖。按常规声明组织源文件，避免用路径属性、内嵌源码或符号链接绕过依赖关系。试玩的工厂调用由会话层管理，三维上下文由渲染器创建。脚本对常见的越界写法做静态检查，仍需人工复核间接依赖和实际数据流。

### 持续集成范围

客户端以桌面键鼠为主，手机入口见[决策 0010](docs/decisions/0010-phone-entry.md)。保留[部署决策](docs/decisions/0002-runtime.md)中的两个 P0 和两个 P1 环境。

| 变更 | 执行范围 |
| --- | --- |
| 每个 PR 和主干推送 | 命名、结构及工具测试。任务、评论、评审与发布内容不在 CI 里查，发出前自己核对 |
| PR 改了 Rust 代码、着色器或清单 | “基本检查”：改到的包和直接依赖它们的包做格式、clippy 和单元测试（要搭整个世界或厂区的几项单元测试除外，见 `tools/ci/basic.py`） |
| 主干每天一次（04:00 UTC 起） | 客户端快检、工业回放、加密连接：clippy 和全部测试（含集成测试），失败自动开 Issue |
| 推送 `v*` 版本标签，或手动启动 | 耗时检查（clippy、玩法与工业测试、加密连接、安卓、性能基准、自动代玩）和全量：“四平台回归”、“正式发版”（客户端全量测试，打包 Windows、Linux、macOS，标签触发时发布为正式 Release） |
| 推送 `v*-rc*` 候选版标签 | 同上，发布为预发布，并用档案优化（PGO）构建客户端与服务端：训练只用无界面场景（`tools/release/pgo.sh`），三个平台各在本平台收数据。滚动版不做。手动启动勾选 `pgo` 会演练一遍训练与优化构建 |

集成测试、玩法、回放、联机整链和多平台打包不在 PR 上跑：改到这些行为的，合并前在本机跑相关测试。正式发版和四平台回归只在发版时运行，涉及平台特有行为或试玩包时，可在任务分支上手动启动。原生测试不代替实际开服和画面验证。分支保护如需必需检查，应选每个 PR 都执行的任务，避免按路径跳过时一直等待。

### 命名与回放

已有命名检查脚本时运行 `python3 -B tools/check_names.py`。对任务或发布草稿可加 `--stdin` 从标准输入检查。脚本只提示已知名称和高风险措辞，不能判断所有新名称、图形、音视频或语境，需逐项人工复核。

协作署名按事件字段识别，不会修改原始文本或提交记录。任务、PR、评论和评审的正文允许已识别的两行请求来源和末尾独立工具署名。提交说明还允许末尾的 `Co-authored-by` 与标准会话字段。正文中提到工具、在署名后追加说明或替换链接，仍按普通文本检查。标题、分支、文件路径、仓库文件和发布说明不享受署名豁免。

含署名的草稿用 `python3 -B tools/check_names.py --event 事件文件路径` 复核，普通 `--stdin` 保持完整检查。适配新工具格式时，按脚本内注释登记完整目标摘要，并用虚构标识补正常和异常样例。不在仓库中保存真实会话地址或身份数据。

规则库只记录规范化长度和摘要。用 `python3 -B tools/check_names.py --fingerprint` 从标准输入逐行生成新规则，去重后加入 `tools/name-rules.sha256`。提交前用 `python3 -B -m unittest discover -s tools` 复核。检查会跳过依赖锁、构建产物和非文本内容。线上任务、评论和发布内容没有 CI 检查，发布前自行检查草稿。

工作区存在时运行以下检查。只改文档时也要检查相对链接、示例及命名。

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json
```

原生客户端另按[桌面指南](client/README.md)在 `client` 工作区执行检查。

## 4. 合并与收尾

实现方在原分支追加修复，评审方复核最新提交。维护者确认验收和阻塞项后决定是否合并，默认压缩为一次提交。未获明确授权时，自动化工具不合并、不清理远程分支。合入后核对关联 Issue，未完成的工作继续跟踪。

合并前最后一步，在本机运行 `python3 -B tools/premerge.py PR号`。PR 的检查跑在当时的主干上，等它跑完，主干往往又进了别的提交。两个各自通过的 PR 先后合入，就可能让主干编译不过。这个脚本确认检查全绿，把 PR 合到此刻的主干上，再跑结构检查和受影响工作区的编译检查，不占 CI。首次要编译依赖，之后一般几十秒。基本检查已经全绿的 PR，只补编基本检查编不到的包（和主干新改动有交叉的、间接依赖本 PR 改动的），没有就不编。两边都改了着色器时，还会校验合起来的内置着色器，编译检查看不出这类错。已获授权合并的，加 `--merge` 会在通过后立即合入，中间不留空档。

| 退出码 | 含义 | 怎么办 |
| ---: | --- | --- |
| 0 | 可以合 | 合入 |
| 1 | 合到最新主干上编译不过或结构超限 | 同步主干，修好再合 |
| 2 | 有冲突、检查没全绿或 PR 已关 | 先处理这些 |
| 3 | 主干自己就不过 | 等主干修好，修主干的 PR 不受影响 |

它只查编译和结构，不跑测试；数量断言一类的冲突仍要看主干的检查。

分支保护、必需检查和审批人数由仓库设置另行管理。

## 5. 认领任务（内容任务与交接任务）

**认领标签**：真正开始做某个 Issue 时，实现方才给它贴上以自己账号命名的标签（如维护者一方是 `kalijerry`）；只是提出、登记或排了计划的不贴。停下不做了就摘掉。没有认领标签的 Issue 谁都可以接，带别人标签的不接。下面的步骤用于带 `help wanted` 的 Issue。

适用于带 `help wanted` 标签的 Issue，人和 AI 实现方都按同一流程。

1. **选任务**：在 带 `overview` 标签的总览 Issue 或标签 `ready` 里挑。只认领 `ready`；`blocked` 要等“依赖与规模”里的前置合并后才开放。分组表见 `docs/tasks/content-groups.md`。
2. **认领**：在 Issue 下评论“认领”。先评论者得，维护者把 Issue 指派给该账号并去掉 `help wanted`。三天没有分支或草稿 PR，维护者可以释放。同时最多认领 2 个。
3. **分支**：从最新 `main` 建 `<类型>/<Issue 号>-<主题>`，例如 `feat/601-bio-crop-crossing`。类型见第 2 节。
4. **一个 PR 一个 Issue**：PR 只对应认领的那一个 Issue，正文单独一行 `Closes #<号>`。范围之外的发现另开 Issue，不顺手改。
5. **写入范围**：只改 Issue“交付物”里列出的路径：本组的机制模块（对应包里新增一个模块文件，`lib.rs` 只加一行 `pub mod`）、测试和数据分片。方块登记、贴图、界面与 `mw-play` 接线由维护者做。Issue 的“不许碰”是硬边界，碰到就会被退回。需要改边界时先在 Issue 评论，等维护者回复。
6. **自检**：提交前跑 Issue 的验收命令，以及
   ```bash
   python3 -B tools/check_structure.py
   python3 -B tools/check_names.py --help   # 命名检查的使用方式；CI 会对全部改动执行
   python3 -B -m unittest discover -s tools
   cargo test -p <涉及的包>
   ```
7. **命名**：Issue 正文、PR、提交、代码和数据里不写第三方名，分工只写“实现方”“评审方”。命名检查失败直接修，不要绕过。
8. **文档**：新增的公开项必须有 `///`，新文件顶部有 `//!`，包保持 `#![warn(missing_docs)]`。
9. **评审与合并**：由评审方按 Issue 验收逐条核对、记录所查 SHA。CI 全绿、依赖前置已合并后，维护者合并并关闭 Issue。

### 标签

| 标签 | 含义 |
| --- | --- |
| `content` | 来自内容登记册的数据任务 |
| `cat:world` `cat:bio` `cat:magic` `cat:power` `cat:logistics` `cat:industry` `cat:endgame` `cat:tools` | 类别 |
| `diff:easy` `diff:medium` `diff:hard` | 难度：纯物品数据、含规则字段、含结构或机器 |
| `phase:first` `phase:later` | 首版范围内、首版之后（已确认取舍 1） |
| `ready` `blocked` | 可立即认领、等前置 |
| `help wanted` | 欢迎外部实现方认领 |
| `overview` | 总览与看板 |
| 账号名（如 `kalijerry`） | 该账号正在做 |
