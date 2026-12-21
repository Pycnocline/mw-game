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

## 参考实现与固件

`tools/worldgen_oracle.py`（及 `worldgen_oracle_*.py`）按本文规则独立重写散列与各公式，不调用 Rust 实现。
`python3 -B tools/worldgen_oracle.py` 写出 `fixtures/worldgen/late-placement-v1.json`，`--check` 核对文件未过期；
`python3 -B tools/test_worldgen_oracle.py` 做自测（已知向量、解析可算的数量、二项区间、性质）。
Rust 测试读固件比对：`crates/mw-oredist/tests/late_placement.rs`、`crates/mw-ruins/tests/late_placement.rs`。
固件里的高度模型是固定整数公式（`flat70`、`terrace`、`gentle`），Rust 测试里按同样公式实现。
规则改动时先改参考实现与说明，再重生成固件，最后改被测代码。
