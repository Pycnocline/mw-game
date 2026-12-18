# mw-game

**[mw-game · 桌面试玩](client/README.md)**　[单线工厂规则](docs/design/simulation/factory-orders.md) · [开发路线](ROADMAP.md) · [运行架构](ARCHITECTURE.md)

**M0 工业订单回放器**　[架构草案](docs/design/simulation/industrial-simulation-rfc.md) · [验收场景](fixtures/orders/gear-v1.json) · [协作指南](docs/guides/collaboration.md)

[模块总览（内部开发用）](docs/overview/README.md) · 开发前请阅读 [协作约定](CONTRIBUTING.md)。先用 Issue 明确验收条件，在任务分支提交，再通过 PR 评审并合入 main。

mw-game 是独立开发的第一人称体素沙盒底座：世界、方块、物品、玩家、界面、存档、联机和模组加载由底座提供，丰富的内容以模组（玩法包）运行在其上。工业工厂是建在底座上的第一个大型玩法包，开发顺序是先底座后工厂，见[决策 0007](docs/decisions/0007-platform-and-dlc.md)。工厂的 M0 先用一条冲压、运输、装配生产线，验证玩家离开后按不同时间间隔查询，库存、在制品和交期都能对得上。程序在命令行运行，验证生产逻辑时无需图形设备或游戏素材。

## 第一人称桌面试玩

每日滚动测试版在 Releases 的 `nightly` 预发布里，下载对应系统的压缩包，解压后直接运行 `mw-game`。也可在 `client` 目录运行 `cargo run --release --locked -p mw-desktop`。详细步骤见[桌面指南](client/README.md)。

## 早期浏览器原型

在发版或手动启动的“本地试玩”任务中下载 `mw-demo`，解压后打开 `mw-demo.html`。也可以在安装 `wasm32-unknown-unknown` 目标后执行 `python3 -B demo/build.py`。浏览器在本机运行三维场景和 [M1 工业引擎](crates/mw-machine/src/orders/mod.rs)。

打开示范产线后，用 G 切断总电源，O 查看订单，右键拆管，Z 装回。存档菜单可新建空白工场、导出存档与生产记录。单人试验场只支持一条生产线。完整操作与无画面复核方法见[试玩指南](demo/README.md)。

## M0 命令行回放

在包含根目录 `Cargo.toml` 的目录运行以下命令。使用项目清单指定的 1.85 或更高版本工具链，首次构建需要下载锁文件中的依赖。

```bash
cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json
```

预期末行如下。

```text
PASS 9 cases, 57 checkpoints, 3 schedules [events, direct, segmented]
```

三种调度分别为逐事件推进、从零一次推进到指定时刻、固定种子随机分段推进。每个检查点均对照独立的预期数据，同时比较三种调度的完整内部状态。三种调度共用逐事件引擎，调度之间的一致性只能验证分段和查询频率不影响结果。事件逻辑由独立推导的检查点核验。M2 将引入跳过重复生产周期的算法。

### 冲压成为瓶颈时

[慢冲压样例](fixtures/orders/slow-press-v1.json)另含 2 个场景、11 个检查点。订单共 4 批，每批 1 件。冲压每批 20 毫秒，比装配的 5 毫秒更慢。正常时最后一批在第 80 毫秒出坯，加上 3 毫秒运输和 5 毫秒装配，在第 88 毫秒交付。

若第 25 毫秒停电，第 40 毫秒复电，第二批已完成的 5 毫秒冲压进度会保留。余下三批分别在第 55、75、95 毫秒出坯，最后一批在第 103 毫秒交付。

```bash
cargo run --locked -p mw-simulator -- fixtures/orders/slow-press-v1.json
```

### 看清一次断电

在下单 305 秒、395 秒和 400 秒时查询同一条生产线。查询时间是从下单开始计算的整数毫秒。

```bash
cargo run --quiet --locked -p mw-simulator -- --at pause_mid_batch 305000
cargo run --quiet --locked -p mw-simulator -- --at pause_mid_batch 395000
cargo run --quiet --locked -p mw-simulator -- --at pause_mid_batch 400000
```

| 时刻 | 发生了什么 | 冲压进度 | 可见的订单交期 |
| --- | --- | ---: | --- |
| 305 秒 | 第 31 批加工中断电，100 件仍在机内 | 5,000 ms | 未知，原因是 `press_power_off` |
| 395 秒 | 恢复供电，原批次继续 | 5,000 ms | 第 1,255 秒 |
| 400 秒 | 第 31 批出坯，第 32 批开工 | 0 ms | 第 1,255 秒 |

查询输出包括累计出坯、在途、排队、装配中、交付数量以及冲压进度。工厂只能按当时已发生的事件给出交期，测试文件里未来的复电计划不能用于提前预测。

### 程序参数

```text
mw-simulator [FILE|-] [--at CASE MILLISECONDS]
```

- 不传文件路径时读取编译时内置的 gear-v1 示例。要测试修改后的数据，显式传入 JSON 文件路径，或者用 `-` 从标准输入读取。
- 默认执行全部验收。检查点不一致时，按架构草案第 2 节的字段顺序报告首个差异，包含场景、毫秒时刻、调度、字段以及预期与实际，进程以非零状态退出。
- 加入 `--at` 可以查询任意时刻的 JSON 快照。查询模式不核验预期字段。使用 `--help` 查看参数顺序。

## 代码边界

| 模块 | 可以从这里读起 |
| --- | --- |
| [mw-core](crates/mw-core/src/lib.rs) | 配方、订单、指令、交期和快照的共享类型 |
| [mw-industry](crates/mw-industry/src/lib.rs) | 时间推进、固定时延运输、暂停恢复、交期计算 |
| [mw-simulator](apps/mw-simulator/src/main.rs) | [外部命令调度](apps/mw-simulator/src/replay.rs)、预期对照、命令行查询 |

首期限定为单订单、两台单批设备、整批一对一转换、无限原料和仓容。运输耗时固定，运输容量无限。所有时间为整数毫秒，拒绝零时长。验收文件沿用尚未正式发布的 v1 格式名，v0.1 草案的旧文件缺少新增必填字段，请使用随包版本。

## 本地检查

运行 `bash tools/check_simulator.sh` 可执行下列检查和显式文件回放。自动检查分别在 `debian:13`、`ubuntu-24.04`、`macos-15` 和 `windows-2025` 环境验证回放器，并核对工具链的目标架构。独立服务端将另行验收。

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

[引擎测试](crates/mw-industry/tests/timing.rs)验证停电、同刻观察和时钟上界。[回放测试](apps/mw-simulator/src/replay.rs)针对不同瓶颈，用只保留已发生指令的副本运行至结束，核验当前预测。[命令行测试](apps/mw-simulator/tests/cli.rs)会故意改错期望值、删掉字段、改变批量和时延，验证回放器确实能识别差异。

M0 保留为逐事件对照。M1 单线工厂增加有限资源、取消订单及存档恢复。[网络原型](network/README.md)单独验证加密连接。正式联机、数学跳算和多核基准仍待实现。
