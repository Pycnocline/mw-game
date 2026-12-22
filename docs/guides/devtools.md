# 开发者工具与 MCP 接口

让开发者和 AI 在游戏运行时动态观察性能、日志和硬件环境。分三层，依赖单向：

| 层 | 位置 | 职责 |
| --- | --- | --- |
| 遥测库 | `crates/mw-telemetry` | 帧时间环、分段耗时、计数器与量表、日志环、系统与显卡参数、卡顿检测与诊断、只读探针。不依赖任何项目模块、窗口或图形库 |
| 游戏接线 | `client/desktop/src/probe.rs` | `--probe` 启动时创建遥测中枢、开放探针、把渲染器的显卡参数交给它，主循环按分段计时，退出时写报告 |
| MCP 服务 | `apps/mw-mcp` | 标准输入输出上的 JSON-RPC，把工具调用转成探针请求。只认识探针协议，不认识游戏内部 |

## 记录的参数

- CPU：型号、逻辑与物理核数、最高频率、缓存、指令集（SSE4.2、AVX、AVX2、AVX-512、FMA、NEON 等）。
- 内存：整机内存；进程驻留内存与线程数（实时）。
- 系统：系统名与版本、内核、架构。不记录主机名和用户名。
- 显卡：名称、厂商与设备编号、类型（独显、集显、软件渲染）、图形后端（Vulkan、Metal、DX12）、驱动与驱动信息、表面格式、多重采样数、呈现模式、纹理边长、数组层数、缓冲区上限等。
- 会话：游戏版本、构建档位、种子、窗口大小等，由接线层用 `set_extra` 追加。
- 运行时：每帧耗时与分段（`update`、`ui`、`render`）、区块数、网格数，其他系统用 `gauge`、`count` 自行登记。

## 使用

```bash
# 启动游戏，开放探针（只监听 127.0.0.1，令牌写入仅当前用户可读的发现文件）
cargo run --release --manifest-path client/Cargo.toml -- --probe

# 构建 MCP 服务
cargo build --release -p mw-mcp
```

### 游戏内面板

探针开启后在游戏里按 **F6**，右侧显示帧时间曲线（绿、黄、红分别为 17 毫秒内、34 毫秒内、更慢）、FPS 与 1% 低帧、各分段耗时与占比、线程 CPU 前几名、GPU 耗时以及 CPU、GPU、驱动、系统信息。探针没开时按 F6 会提示如何开启。

### 卡顿录制

滚动版自带录制。自己构建时加 `--features trace`，正式版不带。

探针开启时，游戏一直在内存里保留最近几秒的时间线：主循环各段、游戏一步的各部分、运行内核的每个系统、每个区块后台任务。某一帧超过 50 毫秒时，把前后几秒存到探针目录（默认是系统临时目录下的 `mw-probe`）的 `trace` 子目录，名为 `hitch-序号.mwtrace`，只留最近 8 份。同一次连续卡顿 10 秒内只存一份。

用调试器窗口查看，滚动版压缩包里自带 `mw-inspector`（Windows 为 `mw-inspector.exe`），源码构建用 `cargo build --release -p mw-inspector`（在 `client` 目录下）：

```bash
mw-inspector                        # 列出探针目录里的录制，也可以把文件拖进窗口
mw-inspector 新.mwtrace 旧.mwtrace     # 打开并对比两份
mw-inspector 文件 --shot 图.png        # 不开窗口，画一张图
```

- 左边选文件，“从运行中的游戏抓一份”会让游戏立刻存下最近几秒。
- 上面一排是每帧的时间，绿、黄、红分别为 60 帧以内、30 帧以内、更慢，点一根就放大到那一帧，左右键换帧。
- 中间是时间线，滚轮缩放，拖动或按住 Shift 滚轮平移，双击看全部。鼠标停在条上看耗时和源码位置。
- 下面三张表：这一帧比平常多花时间的地方、看得见范围内的统计、两份录制对比。

整套计划见[引擎调试器](../design/foundation/engine-debugger.md)。自己加打点写 `mw_telemetry::trace::zone!("名字")`，不要放在逐方块、逐物品的循环里。

### 停住时间，一步一步走

单机里按 **F3+H** 停住游戏时间，世界和玩家都不动，镜头还能转；屏幕下方一直显示停在哪一刻。按 **F3+N** 走 50 毫秒，再按 F3+H 继续。停住时仍可以打开机器和箱子查看、改动。联机时时间由服务端推进，这两个键不起作用。

### 找出从哪一刻开始不一样

同一份存档，用两种推进方式各跑一遍，指出第一次不同的游戏时刻和系统。用来核对“更新频率和线程数不影响工业结果”，也用来查改动是否引入了随帧率变化的行为。不需要窗口和显卡：

```bash
cd client
cargo run --release --locked -p mw-showcase --example state_check -- --world 存档目录 --seconds 60 --a 20x1 --b 60x4
```

- `20x1` 是每秒 20 帧、1 个工业线程。先用相同的两组（`--a 20x1 --b 20x1`）跑一次，确认同样的跑法结果可重复，再改帧率或线程数。
- 先每秒核对一次，发现不同再把那一秒按 50 毫秒细查，报出系统的存档域名和第一个不同的字节。返回码：0 一致，1 出错，3 不一致。
- 运行的是存档副本，原档不动。运行中没有玩家操作。只比活动维度里会存档的系统状态，不比地形和玩家背包。
- 结果会写明有多少系统在这段时间里变过。这个数是 0 时，“一致”说明不了什么，换一份工厂在运转的存档。

### 登记 MCP 服务

滚动测试版压缩包里自带 `mw-mcp`（Windows 为 `mw-mcp.exe`）。它是标准输入输出的 MCP 服务，由 AI 客户端按需拉起，所以先启动游戏（带 `--probe`），再在客户端里登记。把路径换成你解压后的实际位置。

命令行类客户端一般提供“添加 MCP 服务”的子命令，写法是名称加启动命令：

```bash
<客户端> mcp add mw -- "D:\games\mw-nightly-windows-x64\mw-mcp.exe"
```

桌面类客户端在开发者设置里编辑 MCP 配置文件，加入下面的 JSON 后重启客户端：

```json
{
  "mcpServers": {
    "mw": { "command": "D:\\games\\mw-nightly-windows-x64\\mw-mcp.exe" }
  }
}
```

从源码构建时用 `cargo build --release -p mw-mcp`，可执行文件在 `target/release/mw-mcp`。登记后对 AI 说“用 mw 工具看看游戏卡不卡”即可，它会依次调用 `mw_status`、`mw_info`、`mw_diagnose`。

环境变量：`MW_PROBE=1` 等同 `--probe`（从启动脚本或标题菜单入口启动时用它）；`MW_PROBE_PORT` 固定端口；`MW_PROBE_DIR` 改发现文件目录；`MW_PROBE_ADDR` 与 `MW_PROBE_TOKEN` 让 `mw-mcp` 直连指定地址。

## 工具

`mw_status`、`mw_info`（硬件与软件参数）、`mw_frame_stats`（FPS、1% 低帧、p50/p95/p99）、`mw_frames`（逐帧）、`mw_spans`（分段占比）、`mw_hitches`（卡顿帧与最慢分段）、`mw_threads`（逐线程 CPU）、`mw_counters`、`mw_logs`（按序号增量、级别、关键字）、`mw_hotspots`（tick 热点，见下）、`mw_diagnose`（自动结论）、`mw_report`（整份报告）、`mw_read_report`（读退出时写出的 `last-report.json`，游戏关闭后仍可分析）。

## 在代码里埋点

```rust
hub.frame();                       // 每帧开头一次
let _s = hub.span("mesh");         // 离开作用域时计时
hub.gauge("gpu.upload_bytes", n);  // 量表
hub.log(Level::Warn, "stream", "区块加载超时");
```

## 安全与限制

- 探针只读，没有任何修改游戏状态的命令；只绑定回环地址，请求必须带令牌。
- 日志和帧环是有界的，满后丢弃最旧的。`mw_logs` 的 `dropped` 说明丢了多少。
- GPU 耗时（`gpu.frame_ms`，晚两三帧）需要显卡支持时间戳查询，不支持时诊断会说明。逐线程 CPU 采样支持 Linux、Windows、macOS（Windows 与 macOS 用手写系统调用声明，未在真机跑过，靠 CI 的三平台构建与单测验证）。诊断会提示“不在任何分段内”的时间。

## 崩溃报告与内存转储

桌面客户端、无头宿主和独立服务端崩溃（panic）时，会在各自的 `crashes/` 目录写 `crash-<时间戳>.txt`，内容有版本与提交号、系统与显卡信息、玩法包列表、世界配置摘要（种子只记有无）、调用栈和最近日志，路径中的用户目录统一脱敏为 `<HOME>`。报告只留在本地，不会自动上传。

- **调用栈符号**：发布版保留符号表（不含调试信息），栈里有函数名但没有行号；需要行号时用带调试信息的构建复现。
- **内存转储**：默认关闭。设环境变量 `MW_DUMP=1` 开启后，崩溃时在同级的 `dumps/` 目录写 `crash-<同一时间戳>.dmp`（minidump 格式），报告里的 `memory_dump` 行写出文件名。`MW_DUMP_MAX_FILES` 调整保留个数（默认 3），目录总量上限 1 GiB，超出时淘汰最旧的。转储含进程内存，可能包含玩家数据，请自行决定是否外传。
- **读取转储**：Windows 用 WinDbg 或 Visual Studio 打开，Linux 与 macOS 用 `minidump-stackwalk` 等工具，需要对应构建的符号文件。
- **实现**：见 `crates/mw-crashdump`。Windows 与 macOS 直接转储当前进程；Linux 进程无法 ptrace 自己，由崩溃进程启动自身的辅助副本来转储（用环境变量传参），所以宿主 `main` 最前面必须调用一次 `mw_crashdump::run_helper_if_requested()`。Windows 与 macOS 路径目前只做过编译检查，真机转储待实测。


## tick 热点检测

找出最拖慢每拍的系统、64 格区域和单台机器，供 AI 据此优化算法。

- **结构**：检测器在 `mw-telemetry::hotspot`（无项目依赖），挂在 `Telemetry::hotspots()` 上。`mw-runtime` 在调度器给每个系统计时，在 `Sites` 的串行与分区并行路径给每个站点计时。其他 `System` 可用 `Context::hot()` 给内部单元（机器、区域）自己计时，用 `Context::add_work` 自报工作量。关掉 `telemetry` 特性时这些都是空操作。
- **开销**：默认关。关闭时每拍只读一次原子开关，不读时钟、不分配。开启后系统级每拍计时；区域与机器级每 `sample_every` 拍（默认 16）抽样，机器表最多保留 4096 台（按累计耗时）。计时只用墙钟，不进模拟状态，开关不改变确定性。
- **机器身份**：站点以「系统 id + 坐标」标识，并给出所属区域与方块范围。非站点系统（如电网）目前只有系统级耗时。
- **无头导出**：`mw-headless --hotspots out/hot.json [--hotspots-top 20] [--hotspots-sample 16]`，运行结束写出 JSON。
- **时间加速压测（仅开发与测试）**：`cargo run -p mw-headless --features stress -- --modules all --steps 200 --time-scale 100`。每个请求步连续推进 N 拍（总拍数 = steps×N），最终 `digest` 与 `--steps steps×N` 相同，与线程数无关；不写入存档，默认构建与发布构建不含该参数。结束时标准错误输出 `stress` 摘要：拍/秒、机器数、每秒推进的机器步数，以及分系统耗时（自动开系统级计时）。局限：只放大模拟计算量，测不到内存与缓存压力、随台数增长的开销（电网与物流网络重建、空间索引）、存档大小、联机同步量和渲染量；事件驱动的工厂加速后压力可能低于线性放大。数字应与真实台数、1 倍速的对照一起看，不要折算成“等效多少台”。
- **探针与 MCP**：探针命令 `hotspots`（可带 `enable`、`sample_every`、`reset`、`top`）；MCP 工具 `mw_hotspots`，参数相同。有常驻探针的宿主先 `enable=true`，跑一阵再读。导出的文件可用 `mw_read_report` 读取。
- **读法**：`systems` 看哪条玩法线最重；`regions` 看哪个 64 格区域最重（`block_min/max` 为方块范围）；`sites` 看具体哪台机器，`share` 为占区域总耗时比例，`calls` 为抽样内的结算次数。耗时为抽样拍累计，比较排名即可，不等于全程总耗时。
