# world-region-access 分片

外域特产金属、三级远行舱及其组件、发射台、信标与默认着陆点、货运发射与接收、航段燃料和区域旗帜，共 33 个 id（Issue #761）。机制在 `crates/mw-gates/src/world_region_access.rs`，玩法测试在 `crates/mw-gates/tests/world_region_access.rs`。

## 对应关系

- 远行舱后缀 N 即所需能级，舱级（通行等级）L = N − 1：`capsule_t2` 为 1 级，`capsule_t3` 为 2 级，`capsule_t4` 为 3 级。
- 区域通行等级：本土 0，近外域 1，远外域 2，深外域 3。舱级低于目标区域通行等级时不能前往，检查不扣燃料。
- 壳体组件的特产材料只产自通行等级 L − 1 的区域：`capsule_hull_t2`（L=1）只用本土材料，`capsule_hull_t3` 用近外域的钛，`capsule_hull_t4` 用远外域的钨。

## 字段表（`entries[].fields`）

| 字段 | 适用 | 含义 |
| --- | --- | --- |
| `name`、`class`、`desc` | 全部 | 显示名、登记册类别、说明原文 |
| `supplement` | 登记册标“补”的条目 | 补充条目 |
| `region`、`clearance`、`yields`、`used_for`、`ship_level` | 钛矿、钨矿 | 产地、通行等级、产物、所需的壳体与舱级 |
| `ship_level`、`required_energy_level`、`max_clearance` | 远行舱与组件 | 舱级、所需能级、可前往的最高通行等级 |
| `components`、`launch_pad` | 远行舱 | 四种组件与对应发射台（数量待设计） |
| `specialty_material`、`specialty_source_region`、`specialty_source_clearance` | 壳体 | 特产材料及其产地与通行等级 |
| `reads`、`holds`、`previews`、`cargo_step` | 导航核心、燃料仓、货舱 | 读取信标、容纳燃料、往返预览、每 100 份一档 |
| `period_ms`、`capacity`、`flight_ms_per_segment`、`power_draw`、`fuel_formula` | 货运发射台 | 600 秒、400 份、每航段 60 秒、不占电力、燃料公式 |
| `recipes` | 货运发射台 | 每次发射的燃料消耗，`@flight_fuel` 为按公式算出的份数 |
| `unit`、`base_per_segment`、`per_cargo_step_per_segment` | 航段燃料 | 按航段计，每航段基础 40，每档载货另加 10 |

## 暂定

登记册说明没有“暂定”或“提议”的数值，本分片没有 `provisional` 条目。设计文档 `region-access.md` 仍待确认的是 600 秒节拍与 400 份舱容是否自选。

## 待设计

- 远行舱、组件、发射台、信标、接收台、在途面板的制作配方：材料、数量、耗时、机器均未给出，`components` 只列出组成关系。
- 航段燃料与氧化剂的配方、两种成分比例。
- 图纸由勘测进度解锁的数量门槛。
- 燃料仓与货舱的容量、货舱按档的体积，以及货舱 400 份舱容与货运货舱的关系。
- 三面区域旗帜与区域的对应（只写了 a、b、c）。
- 深外域特产如何进入舱级 4 以上设备（本分片只覆盖到三级舱）。
