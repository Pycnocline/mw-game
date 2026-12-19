# 规模基准与内存斜率

一条命令跑完根、`network/`、`client/` 三个工作区的规模曲线和内存斜率短测：

```bash
python3 -B tools/run_scale_bench.py            # 默认档，CI 机器上不超时
python3 -B tools/run_scale_bench.py --full     # 追加修复前仍可跑的更高档
```

产物在 `target/scale-bench/`：`scale-curve.json`（`mw-game/scale-curve/v1`）、`scale-slope.json`、`report.md`、`mem-slope.jsonl`。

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

## 内存斜率短测

固定游戏刻预算（2000 刻预热 + 12000 刻测量），每 500 刻采样 `CountingAlloc` 的存活字节净变化，最小二乘拟合每千刻斜率。斜率超过 16 KiB 且 r² 不低于 0.8 判为上涨。`VmRSS` 只作辅助读数。

- 正常门禁（应平稳）：运行中的物流世界、目录存档写入、联机发布帧和接收端区块修订链（沿漫游路径并淘汰）、客户端被动生物在默认关闭捕获与开启后周期 `drain_actor_deltas()` 两种配置。
- 检测器自检（负样例，应报上涨）：合成只增探针、不淘汰的接收端、开启捕获且不 drain。只验证检测器本身，不作为正常门禁。
- 示例：`apps/mw-headless/examples/mem_slope.rs`、`network/examples/mem_slope.rs`、`client/play/examples/mem_slope.rs`。三处各带一份内容相同的 `scale_curve/alloc.rs` 与 `slope.rs`，`tools/test_check_scale_slope.py` 核对一致。

## 定时运行

工作流 `perf-nightly.yml` 每天运行一次，也可手动触发并勾选满档。它独立于发版流程，报告作为产物 `scale-bench` 保留 30 天。
