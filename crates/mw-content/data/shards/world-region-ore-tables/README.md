# world-region-ore-tables 分片

银矿、外域矿根、铱矿、碎石带矿团矿、零散矿点、外域原矿块、银与铱材料，共 23 个 id，纯数据（Issue #763）。区域对应关系取自 `crates/mw-oredist/data/regions/*.json` 与 `docs/design/world/region-ore-tables.md`，两者目前是提案，因此带数值的条目标 `provisional: true`。

## 字段表（`entries[].fields`）

通用：`name`、`class`（`terrain` 或 `resource`）、`desc`（登记册说明原文）。

| 条目 | 字段 | 含义 |
| --- | --- | --- |
| `ore_silver` | `sources` | 产银的矿床：区域、矿床类型与矿根序号 |
| `ore_silver` | `yields` | 开采得到的材料 |
| `ore_root_5`–`ore_root_11` | `region` | 所属区域：近外域 5、6，远外域 7、8，深外域 9、10，浮礁 11 |
| `ore_root_5`–`ore_root_11` | `kinds` | 引用该矿根的矿床类型；浮礁为空 |
| `ore_root_11` | `reserved` | 浮礁矿根仅预留，表里还没有矿床类型 |
| `ore_iridium` | `specialty_region` / `kind` / `root` | 深外域特产，矿床类型与矿根 |
| `ore_iridium` | `required_energy_levels` | 能级 6、7 设备的原料 |
| `ore_clump_a`–`d` | `clump_type`、`main_ore`、`composition`、`weight`、`has_root` | 矿团类型、主矿、成分与权重、不带矿根 |
| `ore_scatter_*` | `region`、`column`、`counts`、`bands` | 区域、16×16 柱、各深度带固定点数、深度带范围 |
| `ore_scatter_*` | `trace_ore`、`yield_per_mine`、`random` | 痕量矿、每点产 1 块、不随机 |
| `item_ore_chunk_*` | `from_ore`、`specialty_region`、`yields` | 来源矿、特产区域、对应材料 |
| `mat_silver`、`mat_iridium` | `source_ore` | 矿源 |

## 暂定

- 矿团与四处零散矿点的成分、权重、点数（2/4/6）、深度带取自提案阶段的区域表，标 `provisional: true`。

## 待设计

- 碎石带零散矿点：区域表里该区域没有零散矿点配置，痕量矿和点数未给出，`ore_scatter_belt` 只记录“每点 1 块、不随机”。登记册与表不一致，需要确认是否保留。
- 浮礁矿根（11）尚无对应矿床类型。
- 矿团的单团块数范围（设计文档为 20 至 80 块）与成分的块数换算。
- 银、铱的熔炼或选矿配方、原矿块的当量。
- 各矿块的硬度、掉落与所需工具等级。
