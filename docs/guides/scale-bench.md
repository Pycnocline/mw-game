# 规模基准与内存斜率

一条命令跑完根、`network/`、`client/` 三个工作区的规模曲线和内存斜率短测：

```bash
python3 -B tools/run_scale_bench.py            # 默认档，CI 机器上不超时
python3 -B tools/run_scale_bench.py --full     # 追加修复前仍可跑的更高档
```

产物在 `target/scale-bench/`：`scale-curve.json`（`mw-game/scale-curve/v1`）、`scale-slope.json`、`report.md`、`mem-slope.jsonl`、`mixed-factory.json`、`mixed-factory-no-storage.json`。

## 规模曲线

| 子系统 | 单位 | 默认三档 | 示例 |
| --- | --- | --- | --- |
| `machines_star` | 机器台数 | 1k / 10k / 100k | `apps/mw-headless/examples/scale_curve.rs` |
| `machines_trunk` | 机器台数 | 100 / 500 / 2k（`--full` 到 8k） | 同上 |
| `logistics_links`、`logistics_command`、`save_world` | 物流链路数 | 1k / 10k / 100k | 同上 |
| `storage_cabinets` | 储能柜数 | 1k / 5k / 20k（`--full` 到 50k） | 同上 |
| `network_publish` | 生物数 | 1k / 10k / 40k | `network/examples/publish_curve.rs` |

- 计时轮与分配计数轮各自重建场景，计数用示例目标里的 `CountingAlloc`，不污染延迟分位数。
- 安全上限写在报告的 `cap_note`：长干线和储能柜的布置随规模明显变慢，网络单帧有体积上限。
- `tools/check_scale_slope.py` 读取报告，给出分配次数和耗时的分段斜率（低段 `s_low`、高段 `s_high`）与曲率 `Δs`。1 表示线性，2 表示平方。分配次数为主信号。默认只报告；加 `--fail-above` 才失败。
- 尚未覆盖：管道与流体、熔炉、井、多方块。它们需要世界内容注册，另开 Issue 补档。

## 库网单项基准

`cargo run --release -p mw-mod-vault --example vault_scale -- <core|net|jobs|soak> <规模> [次数]`，固定种子，逐次记录耗时并给出 P50、P95、P99 和最大值。`core` 测单个库存，`net` 测满配网络的终端存取与改线，`jobs` 测同时进行的制作任务，`soak` 看连续下单时的常驻内存。对比前后版本时把同一份示例放进两个检出，并用 `taskset` 绑到同一个核。

## 工厂读档与改线

`cargo run --release --locked -p mw-headless --example factory_load -- --cables 1000,10000,100000 --repeat 5`

真实方块场景（每 200 格电缆配 20 块光伏板、5 台机器、1 个电池），走生产的事件入口，分别测一次登记全部设备、区块原样装回、区块带改动装回、各类单格与多格改线、日出／正午／夜间各推进一秒。每项给出中位数、最大值和分配次数。`digest` 是电网、流量、电量和机器状态的摘要，同规模、同 `--repeat` 下优化前后应完全相同。

## 混合工厂

`apps/mw-headless/examples/mixed_factory.rs` 经生产宿主（`mw-factory-host`）布置一座异构工厂：一张电网，多种机器与配方，带分叉口的物品管线，电池。默认 1k、10k 台，`--full` 加 100k；线程数 1、2、4、8。有电池和无电池（`--no-storage`）各跑一遍，因为储能会改变电网走哪条求解路径。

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

工作流 `perf-nightly.yml` 每天运行一次，也可手动触发并勾选满档。它独立于发版流程，报告作为产物 `scale-bench` 保留 30 天。
