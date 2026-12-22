# 帧阶段基准

`mw-game --frame-bench 目录` 不开窗口，用固定机位、固定界面和写死的相机轨迹，量主线程为一帧画面付的 CPU 时间。改渲染准备、绘制记录、界面或 HUD 前后各跑一次。

```bash
cd client && cargo build --release --locked -p mw-desktop --bin mw-game && cd ..
MW_BENCH_WORLD=/路径/存档 MW_BENCH_AT=840,72,60 client/target/release/mw-game --frame-bench 输出目录
```

产物是 `frame-bench.md`（每组画面各阶段的 P50、P99、最大值）和每组三张 PNG。两个版本用同样的参数跑，PNG 应当逐像素相同。

| 环境变量 | 默认 | 含义 |
| --- | --- | --- |
| `MW_BENCH_WORLD` | 种子 2026 的新世界 | 存档目录，在临时副本上打开 |
| `MW_BENCH_AT` | 出生点 | 机位 `x,y,z` |
| `MW_BENCH_RADIUS` | 12 | 水平视距，区块 |
| `MW_BENCH_FRAMES`、`MW_BENCH_ROUNDS` | 300、5 | 每轮帧数、轮数 |
| `MW_BENCH_SIZE` | 1600,1000 | 界面大小，点 |
| `MW_BENCH_RATIO` | 1 | 每点几个像素；软件光栅化时调到 0.25 |

## 画面

| 组 | 相机与区块 | 界面 |
| --- | --- | --- |
| `still-idle` | 不动 | 快捷栏、小地图、时钟 |
| `turn-moving` | 每帧转半度 | 同上，坐标和朝向在变 |
| `walk-moving` | 每帧走 0.1 格 | 同上 |
| `edit-idle` | 不动，每帧重传一个区块 | 不变 |
| `walk-debug` | 走动 | F3 调试面板 |
| `still-inventory`、`walk-inventory` | 不动、走动 | 背包和常驻查询栏 |

## 读数时注意

- 量的是 CPU 侧的准备与记录，不含显卡执行、提交后的驱动线程、世界模拟和区块流式加载。每帧等显卡做完才开始下一帧。
- 没有显卡的机器上，软件光栅化与主线程争用处理器和缓存，绝对值偏大。只比较同一台机器上交替运行的前后两个版本，并把主线程与其余线程绑到不同的核。
- `walk-inventory` 的相机在走，背包和查询栏的内容不变，不代表界面每帧都在变的情形。`edit-idle` 里重传区块的耗时不计入。帧率文字固定不变，游戏里打开帧率显示时数字会跳，界面不会一直整帧沿用。
- 世界加载完就不再推进，地图扫描也停住，所以看不到走动时新列进入小地图的开销。
- 同样的分段在游戏里由探针给出：`draw.scene.*` 与 `draw.hud.*`，见[开发者工具](devtools.md)。
