# magic-ritual-circles-1 分片

环境祭台、三种法阵、熬釜、仪式、供奉台与引信、熬釜基料与修饰、药剂与药瓶，共 30 项。规则见 `mw_rites::magic_ritual_circles_1`，复用 `EnvAltar`、`check_circle`、`Mod`、`add_mod`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` / `fields.tier_range` | 单一档位写 `tier`，区间（如 t1-t3）写 `tier_range` |
| `provisional` | 说明列写“提议”的条目为 true |
| `fields.scan_radius` | 环境祭台统计半径 |
| `fields.radius` / `ritual_tier` | 法阵半径；法阵支持的仪式阶，或仪式所需法阵阶 |
| `fields.capacity_points` / `points` | 熬釜容量；基料、修饰占点 |
| `fields.duration_ms` / `speed_pct_delta` | 仪式持续毫秒、加速百分点 |
| `fields.restore_pct_of_cap` / `cooldown_ms` / `per` | 谐场回涌：回补比例、冷却、按区计 |
| `fields.max_per_circle` / `consumed_at` | 供奉台上限与扣除时机 |
| `fields.duration_mult` / `strength_delta` / `craft_time_pct_delta` | 修饰与巧手药效 |
| `fields.potion` / `family` | 基料对应药剂；药剂类别 |
| `fields.bottles_per_brew` / `empty_recyclable` | 药瓶：每锅出瓶数、空瓶可回收（提议） |
| `fields.unlocks` | 研究项解锁内容 |

无配方：说明列没有给出任何输入、输出、耗时。

## 待设计

- 各仪式的储量成本、供奉物清单：未给，`launch` 由调用方传入成本与供奉物。
- 催长、补谐、丰收、润泽、蓄备的具体数值（加速倍数、增产比例等）：未给，只记效果类别。
- 法阵刻线数量与半径的关系、法阵图案：未给。
- 环境祭台储量与恢复的公式沿用 `EnvAltar`（储量 = 环境分 ×100，恢复 = 环境分每秒），不是登记册给出的数值。
- 速作、轻足、坚韧、明视的药效数值与基础时长、基础强度：未给；药剂只给出倍数与加值。
- 延时、增强能否重复叠加：未说明，按容量限制允许重复（延时 ×2 逐个相乘，增强逐个 +1）。
- 取整：催工耗时与巧手 −20% 的取整方式未说明，按向上取整。
- 谐场回涌对“当前值”的回补量按上限整数百分比向下取整。
- 药剂产出、药瓶回收的配方与来源：未给。
