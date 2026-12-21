# industry-cls-material-later 分片

组号 `industry-cls-material-later`，6 个 id，纯数据，无机制模块。测试：`crates/mw-content/tests/shard_industry_cls_material_later.rs`。数值只取登记册说明列，说明列没有“暂定/提议”字样，所以无条目标 `provisional`。

## 字段表

全部条目为 `material`，`tier` 即加工档。

| 字段 | 含义 |
| --- | --- |
| `hardness` | 硬度 |
| `conductive` | 是否导电 |
| `class` | `alloy`（合金）、`metal`（金属）、`crystal`（晶体）、`mineral`（矿物） |
| `alloy` | 合金为 `true`，金属为 `false`（只在合金与金属条目出现） |
| `parts` | 合金的两种原料材料 id；`ratio` 为 `null`，表示比例未定 |
| `made_in` | 产出它的机器：琥珀金、镍铬由合金炉产出（`base:alloyer_t1`） |
| `uses` | 用途标签 |
| `source` / `ore_block` | 铂：只能从尾砂的痕量成分分出，没有矿石块 |
| `forms` | 玻璃：五种形态（具体五种见待设计）；黏土：粉与碎粉 |
| `made_from` / `made_by` | 玻璃由石英熔成 |
| `block_not_conflicting` | 玻璃材料与已登记的 `base:glass` 方块不冲突（方块由切片合成） |
| `meltable` / `fires_into` | 黏土不可熔，只能烧成耐火砖 |
| `lining_tier` | 镍铬：二级炉衬的发热层 |

## 待设计（说明列未给出，不编造）

- 焊料、琥珀金、镍铬的混合比例（`ratio` 为 `null`）；焊料的合金炉配方由 `industry-cls-machine-later` 的合金炉规则负责，比例也未定。
- 玻璃“五种形态”具体是哪五种，及各自份额。
- 耐火砖本身没有登记 id，`fires_into` 暂用名称字符串；烧制配方、耗时与炉温未给。
- 铂从尾砂里分出的比例（选矿分离器的痕量产出率）。
- 镍铬依赖的 `material:chromium` 由 `industry-structures-later` 登记，分片合并前该 id 在本仓库主线上还不存在。

## 接线时需要

- 材料登记：`mw-items` 的材料表与形态（粉、锭、板、杆、线、碎粉、齿轮、管）需要为这 6 种材料生成物品；玻璃为晶体，沿用晶体命名（晶块、切片）。
- 方块与贴图：本组无方块条目；`base:glass` 方块与玻璃材料的切片合成配方由接线方登记。
- 合金炉配方：琥珀金、镍铬、焊料的投入比例定下后，写进 `industry-cls-machine-later` 的合金炉配方。
