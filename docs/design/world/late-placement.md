# 世界后期放置规则（#1669）

放置规则的设计与取舍见 Issue #1669。本文只登记落地后的固定内容，所有数值是暂定值，标“待平衡”。

## 方块名单

`mw-mod-worldext` 的 `Generators` 自带方块表，后期名单 `LATE` 只在末尾追加。放置规则追加 20 个：

| 组 | 方块 |
| --- | --- |
| 遗迹档案柜 | `ruin_archive`、`ruin_archive_far`、`ruin_archive_deep` |
| 外域露头 | `outcrop_titanium`、`outcrop_tungsten`、`outcrop_iridium`、`outcrop_reef_crystal`、`outcrop_reef_slag` |
| 基础矿露头 | `outcrop_generic`，及 `outcrop_iron` 到 `outcrop_silver` 共 11 种 |

`ruin_archive`、`outcrop_generic` 与 11 种基础矿露头在前期世界分组里登记，`ruin_archive_far`、`ruin_archive_deep` 与 5 个外域露头在世界扩展包登记。`crates/mw-packs/tests/worldext_ids.rs` 核对两边名称齐全、先后一致。

## 盐值

随机量只经 `hash3(seed, 盐, x, y, z)` 派生，不同用途用不同盐，不写 `below(h >> k, n)`。

| 盐 | 用途 | 所在模块 |
| --- | --- | --- |
| `0x308` | 陆地露头候选列：x 偏移取散列高位，z 偏移取旋转 32 位后的高位（#1720 的取法，不另设 `0x309`） | `mw-worldgen` `outcrop.rs` |
| `ROOMS + 9`（`0x5255_0109`） | 遗迹每层档案柜的房间（新增） | `mw-ruins` `plan.rs` |
| `0x4f42_0000` + 区域序号 × 256 + 槽位 | 轨道位：槽 0 判定种类，1、2 取 x、z（区域序号只加 1 会与相邻区域撞盐） | `mw-oredist` `orbit.rs` |

新增盐值在对应 PR 里同步补入本表。

## 露头规则（落地）

- 陆地：矿床锚点不变。每个矿床取候选列 `0..count + 2`，按顺序取前 `count` 个高于海平面且不重复的列，写 `outcrop_*` 替换地表方块，不挖空。
  `count` 来自区域表矿种的 `outcrop_count`（待平衡）：钛 4、钨 3、铱 2，其余 4。
- 方块：区域表矿种可写 `outcrop`（不含前缀）；缺省时基础矿 11 种用各自的 `outcrop_<矿>`，其余主矿用 `outcrop_generic`。
  主区（home）的地表因此也由主矿方块改为露头方块。旧版本 1 的矿床没有露头设置，仍写主矿方块、最多 4 列，逐位不变。
- 浮礁：晶石与熔渣岛在簇正下方一格与朝岛心相邻一格各放 1 个露头（岛顶面），恒为 2 个；冻土岛没有。

## 档案柜与查询（落地）

- 档案柜：每层在两个箱子房取完后，从剩下的候选房间里再取一间（`ROOMS + 9`），柜子放在房间中心、层内最低一格（与箱子同规则）。
  第 1 层 `ruin_archive`（最近矿床）、第 3 层 `ruin_archive_far`（远域）、第 4 层 `ruin_archive_deep`（深层）；第 2 层不放，层图随各层档案附带。
  到达房、楼梯房、箱子房与暗门都不变，遗迹足迹不变，每个遗迹多 3 格。档案内容不写进区块，打开时按种子与锚点现算。
- `mw-ruins::ruin_anchors_in(cfg, seed, height, min, max)`：足迹（锚点 ±9）与闭矩形相交的遗迹锚点，先 z 单元后 x 单元排列；
  与区块阶段共用 `anchor_in_cell`。矩形反向或单元数超过 65,536 返回空。
- `mw-oredist::deposits_in_rect(table, seed, height, [x0, z0, x1, z1])`：锚点落在矩形内的矿床信息（中心、主矿、成分、深度带、矿体格数、矿根），
  与区块阶段共用 `RegionDeposits`。深度带按中心深度：不低于浅层下限为 `shallow`，否则不低于中层下限为 `mid`，其余 `deep`。
  矿体格数逐格数出（半径 ≤ 10 时约 6,600 次判定），按需调用，不缓存。

## 罗盘与档案宿主（落地）

- `compass x z`：取 256 格内最近遗迹的八向方位（0 正东，逆时针），回执为一个字节；没有则回执为空。只有扩展版本有遗迹。
- `archive x y z`：先核对该处（含存档区块）仍是某座遗迹自带的档案柜，玩家拆掉或自行摆放的柜子无效。清单按遗迹与种类缓存在内存里，不存档。
  - 近域（第 1 层）：最近 3 个矿床，等级 1。查询窗口从半边长 256 起按 2 倍翻，直到第 3 近的矿床不超过半边长或到 2048。
  - 远域（第 3 层）：1,024 至 2,048 格环内 3 个，等级 1。
  - 深层（第 4 层）：最近 1 个升到等级 2（暂定）。
  - 只看本区域（home）的区域表矿床。
- 回执每行 `x y z 等级 主矿`，并发 `ArchiveMarked` 事件。宿主把它转成勘探模块的 `mark x y z 等级`；两个接线模块互不依赖，`mw-survey` 不认识生成器。

## 轨道位（落地）

虚拟坐标，不放方块。`mw-oredist::orbit::orbit_slots_in(region, seed, rect)`：只有 `deep`、`reef` 有（可建站体）；单元 512、边距 96、高度 128；
单元判定（万分之一）低于 2500 为气态位，低于 6000 为岩质位，其余没有。相邻轨道位至少相距 193 格。抽吸开工检查 `siphon_start` 接收轨道位，只有气态位可开工。

## 试验地块（落地到纯函数与阶段）

- 格距 128，格 `(i, j)` 可用空间最小角 `[i*128+32, 64, j*128+32]`，范围 `-128..=127`，共 65,536 格。外壳占 `y = 63..=128`。
- `PlotStage` 只写外壳与底面空域标记，不读分配状态。
- `spiral_cell(n)`：分配序号到格坐标的方形螺旋，从 `(0, 0)` 起，先向 -x。
- `mw-gates::PlotAllocations`：玩家到分配序号，存档域名 `pocket-plots`，重置地块不收回序号。

## 单机默认地形（落地）

- 遗迹第 1、3、4 层各有一个 `ruin_sealed_archive`。右键按种子现算：近域取遗迹 1,024 格见方内最近 3 个矿床，远域取 1,024 至 2,048 格环内 3 个，
  深层取最近 1 个并列出伴生矿。结果写进提示，并记为地图标记（单机没有勘探层，不分知识等级）。
- `ruin_compass`：铜锭 4、铁锭 1 在工作台做（待平衡）；手持按使用键报 256 格内最近遗迹的八向方位，北是 z 减小的方向。
- 联机局本机没有世界种子，两样都不处理。

## 尚未接入

- 桌面单机不运行区域生成器：扩展版本的区域矿表、专用露头方块与地形分片只在无窗口宿主里可用（单机默认地形的矿床本来就在地表露出矿石）。
- 深层档案首次开柜的奖杯与第 4 层封门判定。
- 航行台的轨道位列表与站体建造入口。
- 试验地块：单机用 `/dim pocket` 进出固定的第 0 格（真实物料）。地块门、虚拟物料与寄存柜、多人分配记录的读写未接。

## 参考实现与固件

`tools/worldgen_oracle.py`（及 `worldgen_oracle_*.py`）按本文规则独立重写散列与各公式，不调用 Rust 实现。
`python3 -B tools/worldgen_oracle.py` 写出 `fixtures/worldgen/late-placement-v1.json`，`--check` 核对文件未过期；
`python3 -B tools/test_worldgen_oracle.py` 做自测（已知向量、解析可算的数量、二项区间、性质）。
Rust 测试读固件比对：`crates/mw-oredist/tests/{late_placement,orbit_slots}.rs`、`crates/mw-ruins/tests/{late_placement,plot_layout}.rs`、
`crates/mw-mod-worldext/tests/archive_host.rs`。
固件里的高度模型是固定整数公式（`flat70`、`terrace`、`gentle`），Rust 测试里按同样公式实现。
规则改动时先改参考实现与说明，再重生成固件，最后改被测代码。
