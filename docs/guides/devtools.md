# 开发者工具、MCP 接口与 AI 代理测试

让开发者和 AI 在游戏运行时动态观察性能、日志和硬件环境，或通过代理控制接口执行整局功能测试。分三层外加可选代理控制层，依赖单向：

| 层 | 位置 | 职责 |
| --- | --- | --- |
| 遥测库 | `crates/mw-telemetry` | 帧时间环、分段耗时、计数器与量表、日志环、系统与显卡参数、卡顿检测与诊断、只读探针与 `control` 扩展接口（`Extension`、`Mailbox`）。不依赖任何项目模块、窗口或图形库 |
| 游戏接线 | `client/desktop/src/probe.rs` | `--probe` 启动时创建遥测中枢、开放只读探针、把渲染器的显卡参数交给它，主循环按分段计时，退出时写报告 |
| 代理控制层（可选） | `client/desktop/src/agent/`、`client/agent` | 桌面 `--agent`（或 `MW_AGENT=1`）与无头 `mw-agent` 通过 `Probe::start_with` 登记 `agent.*` 命令，由主循环每帧或每轮经 `Mailbox::drain` 执行；未开启时探针仍保持只读 |
| MCP 服务 | `apps/mw-mcp` | 标准输入输出上的 JSON-RPC，把遥测查询与动态 `agent.*` 命令映射为 MCP 工具，并管理 `mw-agent` 与桌面代理子进程生命周期。只认识探针协议，不认识游戏内部 |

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
mw-inspector 结果.mwstates           # 看两次运行从哪一刻起不一样，见下文
mw-inspector 文件 --shot 图.png        # 不开窗口，画一张图；加 --values 画“数值”表
```

- 左边选文件，“从运行中的游戏抓一份”会让游戏立刻存下最近几秒。
- 上面一排是每帧的时间，绿、黄、红分别为 60 帧以内、30 帧以内、更慢，点一根就放大到那一帧，左右键换帧。灰色是主动等待：按帧率上限补足时间、窗口失焦或最小化。快慢只看干活的部分，等待不算慢，也不触发自动留存。
- 中间是时间线，滚轮缩放，拖动或按住 Shift 滚轮平移，双击看全部。鼠标停在条上看耗时和源码位置。
- “显卡”那条轨道是显卡执行每个绘制步骤的时间，和主线程里同名的段对应：主线程那段是录制绘制命令花的时间。主线程长时间停在 `draw.present`、`draw.acquire` 或 `draw.submit`，而显卡轨道是满的，就是在等显卡，该去优化显卡最长的那一步。
- 显卡每一步的长短是准的；它在时间轴上的位置是按“开始执行不早于提交”估出来的，可能比实际略早。显卡不支持分步计时时没有这条轨道。
- 下面几张表：这一帧比平常多花时间的地方、看得见范围内的统计、两份录制对比、随时间变化的数值。
- “数值”表每秒一个点，能往回看十来分钟，比时间线长得多。`mem.process` 是游戏占的内存，`mem.gpu` 是显存，`mem.gpu.` 后面是各用途，`mem.gpu.reserved` 含向驱动要来还空着的部分，`world.chunks`、`world.meshes` 是已加载的区块和现有的网格。联机时另有每类消息一组：`net.recv.`、`net.sent.` 是每秒收、发的字节，`net.wait.` 是这一秒里等回复最久的一次（含排队、建连和重试），`net.fail.` 是失败次数，包括收到了却用不上的区块。种类名在 `network/src/traffic.rs` 登记，新增请求时加一行，漏了会归到 `other`。波动大的排在前面，橙点是一次涨得最多的地方，写明结束前多久。查泄漏时看哪条只涨不跌；某次卡顿对应哪一项猛涨，也从这里看。
- `mem.process` 在 Windows 是私有内存，在 Linux 和 macOS 是常驻内存，不要跨系统比大小。

整套计划见[引擎调试器](../design/foundation/engine-debugger.md)。自己加打点写 `mw_telemetry::trace::zone!("名字")`，不要放在逐方块、逐物品的循环里。

### 停住时间，一步一步走

单机里按 **F3+H** 停住游戏时间，世界和玩家都不动，镜头还能转；屏幕下方一直显示停在哪一刻。按 **F3+N** 走 50 毫秒，再按 F3+H 继续。停住时仍可以打开机器和箱子查看、改动。联机时时间由服务端推进，这两个键不起作用。

### 钉住一个方块看状态

准星指着方块按 **F3+I** 钉住它：屏幕左侧一直显示它的全部状态行，世界里有线框，转开镜头或走远（区块仍加载着）也看得到。机器、发电机、储罐、箱子的内容和准星面板按住 Shift 展开时相同，管道另外列出这一格里的在途货。对着它再按一次，或对着空处按，就松开；对着别的方块按就换过去。

刚变过的行标黄。配合上一节停住时间再走一步，标黄的就是这一步改了的行，后面写着原来的值。没钉方块时不读任何状态。

### 看一帧画面是怎么画出来的

按住 **F3** 再按 **V** 往后、按 **C** 往前，换着看渲染器的中间画面；走到头回到平常画面。屏幕上方写着正在看什么、怎么看、共几张。界面照常叠加在上面，游戏照常能玩。能看的随画质不同：

| 画质 | 能看的 |
| --- | --- |
| 标准 | 重复绘制、深度 |
| 低 | 另有近处阴影图 |
| 高 | 另有远处阴影图、云图、后处理之前的画面 |
| 最高 | 另有天空全景，以及打光之前的各层：表面颜色、朝向、遮蔽、天光、方块光、发光、粗糙度、金属、湿润；开着间接光时还有间接光 |
| 开着时域超分时 | 另有像素移动、不信任历史的地方、放大之后的画面 |

画面不对时顺着往后看，第一张已经不对的，就是出错的那一步。

**F3+J** 临时开关光追全局光照（只在最高档），屏幕上写明现在开没开；离开世界后按设置来。“功能试玩”里的“全局光照”场景就是用来对比它的。

**F3+O** 直接看重复绘制图：每个像素着色了几遍，图例在屏幕上方。大片黄色和红色说明远的先画、近的后盖上，或者树叶、草丛一层叠一层。

- 数的是不透明方块、模型、机器部件和半透明方块，贴图镂空掉的像素也算。不含天空、雨、光束、远景和界面。
- 镂空的像素只数最前面那层实心面之前的，所以树叶处是下限。开了遮挡剔除时仍按没剔除的数。
- 这张图要把方块另画一遍来数，看着它时的帧率和显卡耗时不能当成绩。其余画面只多一次铺屏。
- 资源包自带的着色器没有重复绘制图。

新增中间画面时，在 `client/graphics/src/peek.rs` 或 `voxel/peeks.rs` 加一行，写上是哪张贴图、按什么换算成颜色。

### 找出从哪一刻开始不一样

同一份存档，用两种推进方式各跑一遍，指出第一次不同的游戏时刻和系统。用来核对“更新频率和线程数不影响工业结果”，也用来查改动是否引入了随帧率变化的行为。不需要窗口和显卡：

```bash
cd client
cargo run --release --locked -p mw-showcase --example state_check -- --world 存档目录 --seconds 60 --a 20x1 --b 60x4 --out 结果.mwstates
```

- `--out` 把结果存成文件，用 `mw-inspector 结果.mwstates` 打开（也可以拖进窗口）：每个系统一行，蓝色是在变、两边一样，橙色是两边不一样。先出错的排在最上面，下面跟着不一样的多半是被它带坏的，查的时候从第一行查起。
- `20x1` 是每秒 20 帧、1 个工业线程。先用相同的两组（`--a 20x1 --b 20x1`）跑一次，确认同样的跑法结果可重复，再改帧率或线程数。
- 先每秒核对一次，发现不同再把那一秒按 50 毫秒细查，报出系统的存档域名和第一个不同的字节。返回码：0 一致，1 出错，3 不一致。
- 运行的是存档副本，原档不动。运行中没有玩家操作。只比活动维度里会存档的系统状态，不比地形和玩家背包。
- 结果会写明有多少系统在这段时间里变过。这个数是 0 时，“一致”说明不了什么，换一份工厂在运转的存档。

### 看存档为什么大、保存时在写什么

```bash
cargo run --release --locked -p mw-save --example save_report -- 存档目录 [另一份存档]
```

列出地形和各系统各占多少，再拿磁盘上留着的上一代对照，说明最近一次保存重写了哪些部分、其中内容真变了多少。“重写”远大于“变了”的那一行就是白写的，改成分页（`mw_save::paged`）能省下来。给第二份存档时另列大小差。

- 只读，不改存档。给的是存档目录（里面有 `world.txt`）。
- “变了”按 4 KiB 一块、同一位置比较。中间插进或删掉内容会让后面整体错位，那时它偏大。
- 上一代只差一次保存。刚读档或退出时的那次保存往往和平时不同，要看平时的，先让游戏自动保存几次再跑。

### 登记 MCP 服务

滚动测试版压缩包里自带 `mw-mcp`（Windows 为 `mw-mcp.exe`）与无头代理宿主 `mw-agent`（Windows 为 `mw-agent.exe`）。`mw-mcp` 是标准输入输出的 MCP 服务，由 AI 客户端按需拉起；做性能分析时先启动游戏（带 `--probe`），做功能测试时可直接由 `mw-mcp` 调用 `mw_launch` 启动无头或桌面代理实例。把路径换成你解压后的实际位置。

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

从源码构建时用 `cargo build --release -p mw-mcp`（可执行文件在 `target/release/mw-mcp`）；如需无头代理宿主或桌面端，在 `client` 工作区构建 `mw-agent` 与 `mw-game`。

`mw_launch` 按以下顺序查找可执行文件：
1. 环境变量 `MW_AGENT_BIN`（无头）或 `MW_GAME_BIN`（桌面）；
2. 与 `mw-mcp` 同目录的 `mw-agent` / `mw-game`；
3. 当前工作目录下的 `client/target/release`、`client/target/debug`。

登记后：
- 性能分析：对 AI 说“用 mw 工具看看游戏卡不卡”，它会依次调用 `mw_status`、`mw_info`、`mw_diagnose`，需要时再用 `mw_hitches`、`mw_spans`、`mw_trace` 深挖。
- 整局功能测试：对 AI 说“用 mw_launch 启动超平坦试玩并测试挖掘、背包和截图”，示例流程：
  1. 调用 `mw_launch`（如 `{"target":"headless","trial":"superflat"}` 或 `{"target":"desktop"}`）。`mw-mcp` 会为实例创建独立的临时探针目录（`mw-probe/agent-<pid>-<n>`），经 `MW_PROBE_DIR` 传入并最多等待 90 秒直到 `endpoint.json` 就绪，随后发出 `notifications/tools/list_changed`。
  2. 重新获取工具清单，此时出现宿主登记的 `mw_agent_*` 动态工具（命名规则：点号换下划线并加 `mw_` 前缀，如 `agent.state` → `mw_agent_state`）。
  3. 依次调用 `mw_agent_state`、`mw_agent_act` / `mw_agent_wait`、`mw_agent_inventory`、`mw_agent_command`、`mw_agent_interact` 等核对行为；桌面端调用 `mw_agent_screenshot` 时会自动把 PNG 转成 Base64 `image` 内容返回。
  4. 多实例可用 `mw_targets` 查看并用 `mw_select` 切换当前目标；结束时调用 `mw_stop`（先发 `agent.quit` 请求存档退出，等待片刻后再强制结束）。`mw-mcp` 退出时也会清理自己拉起的子进程。

环境变量：`MW_PROBE=1` 等同 `--probe`（从启动脚本或标题菜单入口启动时用它）；`MW_AGENT=1` 等同 `--agent`（仅桌面端，隐含探针）；`MW_PROBE_PORT` 固定端口；`MW_PROBE_DIR` 改发现文件目录；`MW_PROBE_ADDR` 与 `MW_PROBE_TOKEN` 让 `mw-mcp` 直连指定地址；`MW_AGENT_BIN` 与 `MW_GAME_BIN` 指定 `mw_launch` 使用的可执行文件路径。

## 工具

静态遥测工具（均带 `title` 与 `annotations`）：`mw_status`、`mw_info`（硬件与软件参数）、`mw_frame_stats`（FPS、1% 低帧、p50/p95/p99）、`mw_frames`（逐帧）、`mw_spans`（分段占比）、`mw_hitches`（卡顿帧与最慢分段）、`mw_threads`（逐线程 CPU，支持 Linux、Windows、macOS）、`mw_counters`、`mw_logs`（按序号增量、级别、关键字）、`mw_hotspots`（tick 热点，见下）、`mw_diagnose`（自动结论）、`mw_report`（整份报告）、`mw_trace`（将最近几秒时间线存成 `.mwtrace` 文件并返回路径）、`mw_read_report`（读退出时写出的 `last-report.json`，游戏关闭后仍可分析）。

生命周期工具：`mw_launch`（拉起 `headless`、`desktop` 或 `server` 独立服务端；`headless` 支持 `flat: true`，`desktop` 支持 `save_dir`/`tier`/`compat`/`metal`/`env`，`server` 支持 `world`/`port`/`invite`/`admin`/`view`/`env`）、`mw_targets`（列出托管实例与默认目录实例）、`mw_select`（按探针目录切换当前目标）、`mw_stop`（先发 `agent.quit` 或写 `stop` 文件再收尾）、`mw_batch`（一次顺序执行最多 64 步 MCP 工具，支持 `stop_on_error`）。

代理工具由目标宿主在 `tools` 应答里动态上报，并映射为 `mw_agent_*`：

- 共用（无头与桌面）：`agent.state`（含体征/饱食度/饱和度/进食/氧气/游泳/熔岩/疾跑/潜行/准星生物等扩展字段）、`agent.inventory`（含副手、饰品、背部、升级槽与光标）、`agent.look`、`agent.act`（支持 `pick` 中键选取）、`agent.wait`、`agent.blocks`、`agent.find`、`agent.command`（无头补齐 `/kill`、`/diet`、`/gravity`、`/spawnpoint`、`/cheats`；桌面联机走远程命令提交）、`agent.action`、`agent.interact`、`agent.window`、`agent.window_click`、`agent.events`（记录离散 `fx` 表现事件）、`agent.save`、`agent.quit`、`agent.actors`（活跃生物与死亡残影）、`agent.drops`（地面掉落物）、`agent.spawn_actor`（单机生成生物）、`agent.set_blocks`（单机批量放置最多 512 格）、`agent.trials`（列出全部内置试玩场景）。
- 仅无头：`agent.world`（新建/切换世界，支持 `flat`）、`agent.goto`（沿地面寻路到目标格）。
- 仅桌面：`agent.key`、`agent.mouse`、`agent.text`、`agent.screenshot`（PNG 自动转为 MCP `image` 内容返回）、`agent.ui`、`agent.frames`。

环境变量补充：`MW_SERVER_BIN` 可指定 `mw_launch server` 使用的 `mw-network` 可执行文件路径。

动态代理工具（目标在线且开启控制扩展时出现在 `tools/list`）：
- 共用：`mw_agent_state`、`mw_agent_inventory`、`mw_agent_look`、`mw_agent_act`、`mw_agent_wait`、`mw_agent_blocks`、`mw_agent_find`、`mw_agent_command`、`mw_agent_action`、`mw_agent_interact`、`mw_agent_window`、`mw_agent_window_click`、`mw_agent_events`、`mw_agent_save`、`mw_agent_quit`。
- 仅桌面：`mw_agent_key`、`mw_agent_mouse`、`mw_agent_text`、`mw_agent_screenshot`（额外返回 `image` 内容）、`mw_agent_ui`、`mw_agent_frames`。
- 仅无头：`mw_agent_world`，可选 `mw_agent_goto`。

无头宿主 `mw-agent` 只在收到 `act`、`wait`、`goto` 时按固定步长 0.05 秒推进游戏时间，相同命令序列得到一致的工业状态；也支持 `--script 文件.jsonl` 逐行回放而不开探针。

## 在代码里埋点

```rust
hub.frame();                       // 每帧开头一次
let _s = hub.span("mesh");         // 离开作用域时计时
hub.gauge("gpu.upload_bytes", n);  // 量表
hub.log(Level::Warn, "stream", "区块加载超时");
```

## 安全与限制

- 只读探针仍严格只读：仅 `--probe` 或 `MW_PROBE=1` 时不挂接控制扩展，没有任何修改游戏状态的命令；只有显式传入 `--agent`（或 `MW_AGENT=1`）或运行无头 `mw-agent` 时才开放 `agent.*` 控制命令，`endpoint.json` 会以 `"control": true` 标明。
- 探针只绑定回环地址（`127.0.0.1`），所有请求必须带发现文件里的令牌（Unix 上权限 `0600`）。
- 仅在受信任的本机测试环境开启 `--agent`，因为代理命令可以执行聊天命令、读写存档和结束进程。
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
