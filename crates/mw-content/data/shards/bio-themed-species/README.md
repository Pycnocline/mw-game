# bio-themed-species 分片

七种金属（铁、铜、锡、铅、锌、镍、金）的基质作物、种子与含矿蜂巢，共 21 项。规则见 `mw_crops::bio_themed_species`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`crop`、`seed`、`comb` |
| `fields.role` | 条目作用：`crop`、`seed`、`comb` |
| `fields.substrate`、`substrate_offset` | 作物所需基质矿块，位置为作物正下方第 2 格（偏移 -2） |
| `fields.rate_milli` | 基础速率：作物为每次收获、蜂巢为每个蜂箱周期的千分件 |
| `fields.cap_items` | 每次收获或每周期至多产出的碎粉件数，值为 1 |
| `fields.produce` | 作物收获物，碎粉 |
| `fields.crop`、`sources` | 种子对应作物；来源为野生菜园或杂交突变 |
| `fields.recipes` | 蜂巢离心：`inputs`、`outputs`（1 碎粉）、`byproduct`（尾砂）、`machine` |

`provisional: true` 的条目：七个作物（数值登记册标“暂定”）和七个蜂巢（基础速率登记册写“约 500”）；种子无数值，不标。

## 待设计

- 作物的气候窗口、阶段数、阶段时长：未给，没有编造，作物行不含这些字段（规则里由调用方传入）。
- 离心产出的尾砂数量：登记册只写“与尾砂”，未给数量。
- 离心耗时、机器：耗时未给；机器 `base:centrifuge_t1` 取自设计文档的循环表，不是登记册说明列。
- 种子的野生菜园抽取权重与杂交突变行（概率、条件）：未给。
- 含矿品种的蜂群突变行、催化条件（近旁矿根）：属蜂群遗传，不在本分片。
- 能耗下限核对（每份金属耗能不低于矿物处理）：登记册未给能耗数值。
