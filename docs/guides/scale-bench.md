# 性能基准：前后对比、规模曲线与内存斜率

## 做性能优化时怎么用

在自己的分支上跑一条命令，把打印出的表贴进 PR：

```bash
python3 -B tools/compare_bench.py --base origin/main                              # 全部场景
python3 -B tools/compare_bench.py --base origin/main --only machines_trunk        # 只测相关场景，几分钟
python3 -B tools/compare_bench.py --base origin/main --only machines_trunk --full # 追加更高规模档
```

脚本在独立工作树里构建基线，与当前工作区（含未提交改动）在同一台机器、同一个核上交替测量。`--max-n 10000` 可跳过大档。产物在 `target/bench-compare/`：`report.md` 和 `compare.json`（`mw-game/bench-compare/v1`）。

测量时不要在同一台机器上跑编译或别的基准。没有安静的机器时，在 Actions 页面手动运行“性能基准定时运行”，选自己的分支，“对照”填 `main`。

基线默认换上当前版本的场景源码，两侧只差生产代码，所以新加的场景也能测旧版本。旧版本接口不同而编译失败时，加 `--base-scenes` 改用它自己的场景，仅限已经含有本方法的提交。某组场景在基线上构建不了时，报告开头写明跳过了哪些，其余照测，退出码为 4（有确认的退化时仍为 1）。

| 退出码 | 含义 |
| --- | --- |
| 0 | 没有退化 |
| 1 | 有确认的退化 |
| 2 | 自检不符合预期，或参数错误 |
| 3 | 有变慢但不确定，报告开头逐项列出。换安静的机器重跑，或加 `--rounds 10` |
| 4 | 没测完：构建失败、取不到基线、场景名不存在，有场景在基线上构建不了，或点名的场景没有不超过 `--max-n` 的档位。已测完的场景仍在报告里 |

## 方法

- **固定工作量**。种子固定为 42，每刻 50 ms 游戏时间，预热 40 刻（混合工厂 120 刻），采样 400 刻（`save_world` 为 120 刻）。刻数不随墙钟调整。末状态摘要在各轮、计时与计数两遍之间必须一致，否则直接报错。取摘要和建场景不计入耗时。
- **绑核**。Linux 上用 `taskset` 绑到编号最大的可用核，并核对进程实际允许的核。没有 `taskset` 时不绑，报告注明原因。`--pin 0-3` 供多线程场景用，`--pin off` 关闭。
- **多轮**。每侧默认启动 5 次，按 ABBA 次序交替。机器持续变快变慢不会造成误报，但会让结论变成“不确定”。
- **去噪**。第 i 刻在各轮的工作量完全相同，所以逐刻取各轮最小值，再从这条曲线取均值、P50 与 P99。外部干扰只会让某一刻变慢，取最小值能去掉它，场景自身的尖峰每轮都在，会保留。
- **只展示不判定的数**。原始 P99、原始 P999、最大值、抖动（各刻相对该刻中位数的绝对偏差的中位数）取自全部原始样本，受机器干扰大。P999 至少要 1000 个样本。

## 判定规则

| 指标 | 变化下限 | 判退化的下限 | 绝对下限 | 是否要求显著并复现 |
| --- | --- | --- | --- | --- |
| 分配次数 | 1% | 1% | 每刻 1 次 | 否，是确定量 |
| 分配字节 | 1% | 1% | 每刻 64 字节 | 否，是确定量 |
| 均值、P50 | 5% | 10% | 2 µs | 是 |
| P99 | 10% | 10% | 2 µs | 是 |
| 建场景 | 20% | 20% | 5 ms | 是 |

- **显著**。慢的一侧用全部轮次去噪，快的一侧任取两轮去噪、用其中最差的结果，仍然相差超过下限才算。这样碰巧抽中几次快轮不会被当成差距。
- **复现**。耗时变化过线时自动再测一批，仍是一票对一票时测第三批。至少两批同方向显著才判“退化”或“变快”，合并后仍过线但不够两批的标“变慢？”“变快？”。
- **幅度**。均值和 P50 变化在 5% 到 10% 之间时，即使每批都显著也只标“变慢？”，不判失败。换一个二进制，同样的指令也会因代码摆放位置不同而快慢差几个百分点。CI 上 `storage_cabinets` 曾稳定慢 5%，用 `valgrind --tool=callgrind` 数出两侧每刻都是 180183 条指令。遇到这个区间，照此比一次指令数（用两种 `--ticks` 各跑一遍相减，去掉建场景），指令数没变就不是代码变慢。
- 分配次数和字节优先于耗时。报告里的数值是全部批次合并后的结果。
- 备注“末状态摘要不同”表示规则或存档格式变了，耗时变化里含工作量的变化。备注“两侧二进制相同”表示两个版本对该场景没有差别。

## 误差实测

同一提交在 4 核云主机上绑核测 16 轮，随机抽 5 轮对 5 轮。表中是去噪后两次结果的最大相对差：

| 场景 | 均值 | P99 |
| --- | --- | --- |
| 1k 及以下各档 | 0.6%–4.4% | 1.1%–3.8%，`save_world` 14% |
| `storage_cabinets` 5k | 0.8% | 0.9% |
| `logistics_*`、`save_world` 1 万 | 10%–20% | 7%–21% |
| `machines_trunk` 2k、`machines_star` 1 万 | 25%–32% | 12%–28% |

同样的方法在 CI 的托管机器上稳得多：默认档 21 个档位里，生产代码相同的两侧 P99 最大相对差 1.6%，均值最大 1.5%。要判断大档一两成的变化，优先用 CI 手动运行。

大档的误差来自整个进程偏快或偏慢，数据量在二级缓存容量附近时最明显，加长采样去不掉。所以大档只差一两成时常标“变慢？”，此时看分配次数和小档，或加轮数。同一批数据上，同码对比单批误判为退化或变快的比例不超过约 1%；均匀变慢两成时，1k 及以下各档的均值单批检出 68%–100%。

## 已知盲区

- 位置每轮都不同的卡顿（线程竞争、随机哈希等）会被逐刻取最小值抹掉。单轮原始 P99 的中位数相差超过 1.5 倍而去噪值持平时，备注栏会提示，不判失败。
- `logistics_*` 约每十刻才干一次活，P50 是空转刻，只看均值和 P99。
- 现有场景都是单线程。

## 判定器自检

`python3 -B tools/compare_bench.py --self-check` 约十秒（不含编译）。它用一段合成负载原样重跑一次，再分别注入三种已知退化：多做三成工作、线性改平方、每刻多一次分配。原样必须不报退化，三种退化必须都被抓出，否则退出码为 2。自检与正常门禁分开，夜间运行先跑自检。统计与判定规则另有 `tools/test_bench_stats.py`。

## 规模曲线

只看当前版本用 `python3 -B tools/run_scale_bench.py [--full]`，产物在 `target/scale-bench/`：`scale-curve.json`（`mw-game/scale-curve/v2`）、`scale-slope.json`、`report.md`、`mem-slope.jsonl`。

| 子系统 | 单位 | 默认三档 | 示例 |
| --- | --- | --- | --- |
| `machines_star` | 机器台数 | 1k / 10k / 100k | `apps/mw-headless/examples/scale_curve.rs` |
| `machines_trunk` | 机器台数 | 100 / 500 / 2k（`--full` 到 8k） | 同上 |
| `logistics_links`、`logistics_command`、`save_world` | 物流链路数 | 1k / 10k / 100k | 同上 |
| `items_relink`、`fluids_relink` | 管线数，每刻拆一条再接回 | 1k / 10k / 50k | 同上 |
| `routed_edit` | 路由管格数，每十刻改一格 | 1k / 10k / 100k | 同上 |
| `storage_cabinets` | 储能柜数 | 1k / 5k / 20k（`--full` 到 50k） | 同上 |
| `light_edit`、`light_reload` | 区块数 | 300 / 1200 / 5k | 同上，每刻改一格方块或换入一个区块，再把光照算完 |
| `fluid_lines`、`fluid_lines_stuck` | 流体管线数 | 1k / 10k（`--full` 到 50k） | `apps/mw-headless/examples/site_curve.rs` |
| `structures_edit`、`structures_load` | 多方块窑数 | 1k / 10k | 同上 |
| `mixed_factory`、`mixed_factory_no_storage` | 机器台数 | 1k / 10k | `apps/mw-headless/examples/mixed_curve.rs` |
| `network_publish` | 生物数 | 1k / 10k / 40k | `network/examples/publish_curve.rs` |
| `furnaces` | 熔炉座数 | 1k / 10k / 40k | 同上 |

- 安全上限写在报告的 `cap_note`：长干线和储能柜的布置随规模明显变慢，网络单帧有体积上限。
- `tools/check_scale_slope.py` 给出分配次数和耗时的分段斜率（低段 `s_low`、高段 `s_high`）与曲率 `Δs`。1 表示线性，2 表示平方。默认只报告；加 `--fail-above` 才失败。
- v2 的耗时与分配次数按 50 ms 一刻计，且不含取摘要的开销，不能与 v1 的数字直接比较。
- `fluid_lines` 全部管线都在流动；`fluid_lines_stuck` 只有百分之一在流动，其余目标罐已满，专门看休眠是否失效。两者直接推进游戏管道网络所用的 `LinkSet`，不含建网与接口授权。
- `structures_edit` 每刻在 32 座窑上各拆或补一块砖，`structures_load` 每刻有一个区块重新载入。
- `furnaces` 测熔炼规则本身，不含单机与服务端各自的调度；服务端平时是一次补算一大段。
- 混合工厂只看整刻，单个子系统的退化要达到整刻的 5% 才看得出来，细分请跑对应的单项场景。它预热 120 刻，此前还有机器没开工。
- 尚未覆盖：抽取流体的井，以及多线程推进。
- 多方块另有独立示例，规模更大，未并入上面的报告：`cargo run --release --locked -p mw-mod-structure --example structure_index`，测 1k / 10k / 100k 台窑体的单次编辑、单个区块加载与读档，主信号是每次的结构检查次数。

## 新增场景

1. 在 `scale_curve.rs` 的 `CASES` 加一行：名称、单位、档位、采样刻数、`build`、`step`、`digest`。
2. `step` 只推进一刻，`digest` 返回能反映全部产出的摘要。随机数只用 `tick::SEED`。
3. 确认场景在“预热 + 采样”刻内一直有活干，不会缺料停工。
4. 需要别的工作区或多线程时，单独写一个示例，用 `scale_curve/tick.rs` 输出 `mw-game/scale-samples/v1`，再在 `tools/bench_exec.py` 的 `SUITES` 登记。必须支持的参数见该文件开头。

## 库网单项基准

`cargo run --release -p mw-mod-vault --example vault_scale -- <core|net|big|jobs|soak> <规模> [次数]`，固定种子，逐次记录耗时并给出 P50、P95、P99 和最大值。`core` 测单个库存，`net` 测满配网络的终端存取与改线，`big` 同 `net` 但把所有分支接成一张网，`jobs` 测同时进行的制作任务，`soak` 看连续下单时的常驻内存。对比前后版本时把同一份示例放进两个检出，并用 `taskset` 绑到同一个核。

## 工厂读档与改线

`cargo run --release --locked -p mw-headless --example factory_load -- --cables 1000,10000,100000 --repeat 5`

真实方块场景（每 200 格电缆配 20 块光伏板、5 台机器、1 个电池），走生产的事件入口，分别测一次登记全部设备、区块原样装回、区块带改动装回、各类单格与多格改线、日出／正午／夜间各推进一秒。每项给出中位数、最大值和分配次数。`digest` 是电网、流量、电量和机器状态的摘要，同规模、同 `--repeat` 下优化前后应完全相同。

## 寻路

`cargo run --release --locked -p mw-mod-automation --example route_bench` 测提前停止的寻路、按块失效的路线缓存和成环枚举，每项先核对结果与全图搜索相同。

`routed_edit` 的 10 万格档在路线全部失效的旧版本上每刻要几十秒，对比旧版本时加 `--max-n 10000`。

## 混合工厂

前后对比用 `compare_bench.py --only mixed_factory,mixed_factory_no_storage`，单线程、只看整刻。本节的命令只测当前版本，给出分项耗时并核对各线程数状态一致。

`apps/mw-headless/examples/mixed_factory.rs` 经生产宿主（`mw-factory-host`）布置一座异构工厂：一张电网，多种机器与配方，带分叉口的物品管线，电池。夜间运行测 1k、10k 台，线程数 1、2、4、8，满档也一样：约 1 万台以上时电网树过深会退回慢求解，一刻要几秒到几十秒（#2048），修好后再加回 100k。手动可用 `--sizes` 指定。有电池和无电池（`--no-storage`）各跑一遍，因为储能会改变电网走哪条求解路径。

```bash
cargo run --release --locked -p mw-headless --example mixed_factory -- --sizes 1000,10000 --check
```

每步 50 毫秒游戏时间，分项记录中位数、P99 和最大值：`events`（喂事件与重建检查）、`orders`、`solve`（电网求解）、`event_limits`、`logistics`、`advance`、`total`，另记存档耗时与字节数。分项来自生产推进自带的阶段通知。

回归门禁只用不随机器快慢变化的量：

- 同一规模下各线程数的存档域字节摘要必须一致。
- 单线程每步分配次数随机器数的增长指数不超过 1.3。
- 物流线要有货物在途或已入箱，防止场景没跑起来还照样通过。

耗时只记录，不设门禁。

## 内存斜率短测

固定游戏刻预算（2000 刻预热 + 12000 刻测量），每 500 刻采样 `CountingAlloc` 的存活字节净变化，最小二乘拟合每千刻斜率。斜率超过 16 KiB 且 r² 不低于 0.8 判为上涨。`VmRSS` 只作辅助读数。

- 正常门禁（应平稳）：运行中的物流世界、目录存档写入、联机发布帧和接收端区块修订链（沿漫游路径并淘汰）、客户端被动生物在默认关闭捕获与开启后周期 `drain_actor_deltas()` 两种配置。
- 检测器自检（负样例，应报上涨）：合成只增探针、不淘汰的接收端、开启捕获且不 drain。只验证检测器本身，不作为正常门禁。
- 示例：`apps/mw-headless/examples/mem_slope.rs`、`network/examples/mem_slope.rs`、`client/play/examples/mem_slope.rs`。三处各带一份内容相同的 `scale_curve/alloc.rs` 与 `slope.rs`，`tools/test_check_scale_slope.py` 核对一致。

## 定时运行

工作流 `perf-nightly.yml` 每天运行一次，依次跑自检、与基线对比、混合工厂与内存斜率。确认的退化会让任务失败，“变慢但不确定”只发警告。报告打印在日志里，并作为产物 `scale-bench` 保留 30 天。手动运行可勾选满档、指定对照。

基线是 `tools/perf-baseline.json` 里的一个提交，不是一组耗时数字。共享机器的处理器型号每次可能不同，存下来的耗时不可比，所以每次都在同一台机器上重建基线再测。确认接受一次变慢，或优化合入后要守住新水平时，把 `commit` 换成 `main` 上的新提交并写明 `reason`。
