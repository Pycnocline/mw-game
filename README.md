<p align="center">
  <img src="assets/readme/banner.svg" alt="mw-game" width="100%">
</p>

<p align="center">
  <b>用 Rust 写的第一人称体素沙盒底座，工业工厂是建在它上面的第一个大型玩法包。</b><br>
  本机单人 · 远程联机 · 原生桌面 · 相同输入得到相同的工厂状态
</p>

<p align="center">
  <a href="client/README.md">桌面试玩</a> ·
  <a href="ROADMAP.md">开发路线</a> ·
  <a href="ARCHITECTURE.md">运行架构</a> ·
  <a href="VISION.md">愿景</a> ·
  <a href="docs/overview/README.md">模块总览</a> ·
  <a href="CONTRIBUTING.md">参与贡献</a>
</p>

<p align="center">
  <img src="assets/readme/hero-headland.jpg" alt="落日海岬与海蚀柱，海面映着夕阳与云层，近处山坡开满野花" width="100%">
</p>

## 这是什么

mw-game 把世界、方块、物品、玩家、界面、存档、联机和模组加载做成底座，丰富的内容以玩法包的形式运行在上面。先把底座做稳，再做工业工厂，顺序见[决策 0007](docs/decisions/0007-platform-and-dlc.md)。

- **底座与玩法包**：底座自身是完整可玩的方块沙盒（按种子或超平坦建世界、拆建采集、背包合成、熔炉、生存与创造、多维度、生物与战斗、存档备份）；工业工厂、物流、电力、库网、农耕、畜牧、战斗、魔法、终局等玩法包经 `mw-packs` 统一接入。
- **一份规则，两种模式**：单人游戏在进程内运行本地模拟，联机只连远端服务端；独立服务端无需客户端、图形设备或桌面环境，两边共用同一套生产规则。
- **工业只认游戏时间**：同样的输入，换更新频率、线程数或推进方式，得到的库存、在制品和交期完全一致。预留、在制、运输和交付分别记账，每批货只属于一处。
- **立体机器与大型厂区**：多档加工设备使用立体造型，支持按图纸一键搭建整座厂房与核电站，内置电池厂区、炼化厂区等样板，以及轨道大环与熔星炉等巨型结构。
- **可拼装载具与自动化建造**：用方块拼装车、船、飞艇和飞机（可携带机器与电网）；单机指挥台提供俯视规划与切面视角，并可配合工程仓与飞行机自动搬运搭建。
- **自研渲染与超分**：原生桌面客户端支持高档及最高档（`--top`）光影、光追全局光照、云海与远景地形、水面反射与生态水色过渡、积雪与分区雨雪天气；内置自研、通用（Vulkan，或 macOS 13+ 系统级 MetalFX）及 Windows Vulkan 可选的 XeSS-SR 超分。材质、模型和界面由默认脚本生成的材质包提供，可整体替换。
- **内置功能试玩**：标题菜单左下角的“功能试玩”内置 20 个独立场景，覆盖载具、炸药、库网、指挥台、熔星炉、核电站、电池厂房及五处光影景观。
- **边界清晰**：依赖方向单一，每个手写源文件不超过 300 行、24 KiB，由 `tools/check_structure.py` 在 CI 里把关。

## 画面

<table>
  <tr>
    <td width="50%"><img src="assets/readme/star-forge.jpg" alt="暮色星空下的熔星炉巨构，核心发光并射出上下贯穿的等离子光束"><br><sub>熔星炉与外环</sub></td>
    <td width="50%"><img src="assets/readme/steelworks-hall.jpg" alt="红色波纹墙轧机厂房内部，含发光加热炉、轧机机组、黄色高架走道与运输小车"><br><sub>全尺寸轧机厂房与厂内物流</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/chip-hall.jpg" alt="洁净室芯片厂房内部，排列着带青色灯带的立体造型机器、格栅地面与运输小车"><br><sub>立体造型机器与芯片厂房</sub></td>
    <td width="50%"><img src="assets/readme/misty-river.jpg" alt="晨雾笼罩的河面泛着日光反光，前景是木顶小屋与草丛，远方是雾林山丘"><br><sub>晨雾河岸、生态与水面反光</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/garden-ring.jpg" alt="站在大环内侧仰望弯曲向上延伸的石砖路，两侧是发光路灯、树木与蓝天白云"><br><sub>轨道大环内侧视角</sub></td>
    <td width="50%"><img src="assets/readme/lamp-room.jpg" alt="暮色下的木屋门口，墙上火把照亮木地板、天花板与木栅栏，木凳投下清晰阴影，门外是星空与晚霞"><br><sub>火把光影与室内间接光照</sub></td>
  </tr>
</table>

<sub>以上均为客户端离屏渲染的实机截图（`--snapshot`，最高档光影 `--top`，`MW_GLOW=1`，macOS / Metal 1600×1000，无界面与调试信息）。</sub>

## 快速开始

**直接玩**：到 Releases 的 `nightly` 预发布下载对应系统的压缩包（Windows x64、Linux x64、macOS Apple 芯片版），解压后运行 `mw-game`。每期 `nightly` 同时发布独立服务端与物品百科，测试场景可从标题菜单的“功能试玩”直接进入。

**从源码运行**（Rust 1.92.0）：

```bash
cd client
cargo run --release --locked -p mw-desktop --bin mw-game
```

可选启动参数（如 `--low`、`--high`、`--top`、`--compat`、`--snapshot`）、按键、命令和超分说明见[桌面指南](client/README.md)。安卓入口（`client/android`，最低 Android 9 / Vulkan 1.1）正在推进，见[决策 0010](docs/decisions/0010-phone-entry.md)。

## 路线

| 阶段 | 内容 |
| --- | --- |
| 底座 | 世界与流式加载、玩家与统一物理、界面、存档、联机、多维度、模组接口 |
| 玩法包 | 工业工厂、物流、电力、库网、农耕、畜牧、战斗、魔法、终局，统一经 `mw-packs` 接入 |
| 多端与画质 | 桌面原生客户端、滚动测试版与功能试玩；手机入口（安卓）与画质/超分持续打磨 |
| 之后 | 更大规模的工厂、多核模拟、运行期模组接口与性能兜底 |

详细排期见 [ROADMAP.md](ROADMAP.md)，设计文档索引见 [docs/README.md](docs/README.md)，模块分工见[模块总览](docs/overview/README.md)。

## 致谢

很多玩法想法受社区里的模组和整合包启发，名单见 [CREDITS.md](CREDITS.md)，游戏主菜单的“致谢”页显示同一份内容。独立声明也在这份文件里。

## 参与开发

开发前请阅读[协作约定](CONTRIBUTING.md)：先用 Issue 明确验收条件，在任务分支提交，再通过 PR 评审并合入 main。本地检查：

```bash
python3 -B tools/check_names.py
python3 -B tools/check_structure.py
python3 -B tools/check_doc_links.py

cd client
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

---

<details>
<summary><b>M0 工业订单回放器与早期原型（命令行，无需图形设备）</b></summary>

M0 先用一条冲压、运输、装配生产线，验证玩家离开后按不同时间间隔查询，库存、在制品和交期都能对得上。[架构草案](docs/design/simulation/industrial-simulation-rfc.md) · [验收场景](fixtures/orders/gear-v1.json) · [协作指南](docs/guides/collaboration.md) · [单线工厂规则](docs/design/simulation/factory-orders.md)

### 早期浏览器原型

本地构建：在安装 `wasm32-unknown-unknown` 目标后执行 `python3 -B demo/build.py`。浏览器在本机运行三维场景和 [M1 工业引擎](crates/mw-machine/src/orders/mod.rs)。

打开示范产线后，用 G 切断总电源，O 查看订单，右键拆管，Z 装回。存档菜单可新建空白工场、导出存档与生产记录。单人试验场只支持一条生产线。完整操作与无画面复核方法见[试玩指南](demo/README.md)。

### M0 命令行回放

在包含根目录 `Cargo.toml` 的目录运行以下命令。使用项目清单指定的 1.92 或更高版本工具链，首次构建需要下载锁文件中的依赖。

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

### 代码边界

| 模块 | 可以从这里读起 |
| --- | --- |
| [mw-core](crates/mw-core/src/lib.rs) | 配方、订单、指令、交期和快照的共享类型 |
| [mw-industry](crates/mw-industry/src/lib.rs) | 时间推进、固定时延运输、暂停恢复、交期计算 |
| [mw-simulator](apps/mw-simulator/src/main.rs) | [外部命令调度](apps/mw-simulator/src/replay.rs)、预期对照、命令行查询 |

首期限定为单订单、两台单批设备、整批一对一转换、无限原料和仓容。运输耗时固定，运输容量无限。所有时间为整数毫秒，拒绝零时长。验收文件沿用尚未正式发布的 v1 格式名，v0.1 草案的旧文件缺少新增必填字段，请使用随包版本。

### 本地检查

运行 `bash tools/check_simulator.sh` 可执行下列检查和显式文件回放。自动检查分别在 `debian:13`、`ubuntu-24.04`、`macos-15` 和 `windows-2025` 环境验证回放器，并核对工具链的目标架构。独立服务端将另行验收。

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

[引擎测试](crates/mw-industry/tests/timing.rs)验证停电、同刻观察和时钟上界。[回放测试](apps/mw-simulator/src/replay.rs)针对不同瓶颈，用只保留已发生指令的副本运行至结束，核验当前预测。[命令行测试](apps/mw-simulator/tests/cli.rs)会故意改错期望值、删掉字段、改变批量和时延，验证回放器确实能识别差异。

M0 保留为逐事件对照。M1 单线工厂增加有限资源、取消订单及存档恢复。[网络原型](network/README.md)单独验证加密连接。正式联机、数学跳算和多核基准仍待实现。

</details>
