# magic-life-essence-altar 分片

生质、祭坛核心三级、符文、生质反应釜、区域装置、储质宝珠及原料，共 20 项。规则见 `mw_rites::magic_life_essence_altar`，复用 `Altar`、`Account`、`reactor_ml`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位 |
| `provisional` | 说明列写“提议”的条目为 true |
| `fields.class` | 登记册类别 |
| `fields.rune_slots` / `base_cap_ml` / `base_speed_per_s` | 核心符文位、基础储量（毫升）、灌注速度（毫升每秒） |
| `fields.cap_ml_delta` / `speed_per_s_delta` | 容量、速度符文的增量 |
| `fields.cost_pct_delta_each` / `max_effective` / `rounding` | 效率符文：每枚灌注消耗百分点变化、至多生效枚数、取整方式（提议） |
| `fields.orb_transfer_pct_delta_each` | 导流符文：每枚宝珠转入速度增幅（提议） |
| `fields.ml_per_unit` / `input` / `output` | 反应釜：每份毫升数、原料、产物 |
| `fields.account_cap_ml` | 储质宝珠对应的账户上限 |
| `fields.unlocks` | 研究项解锁的装置 |
| `fields.draws_from` / `sinks_to` | 区域装置的取用来源或去向（来自说明列） |

无配方：说明列没有给出任何输入、输出、耗时。

## 待设计

- 灌注配方本身（输入、基础生质消耗、耗时、三级灌注配方内容）：未给，`infusion_cost_ml` 只实现符文折算，基础消耗由调用方传入。
- 导流符文的取整方式、宝珠向账户转入的基础速度：未给；代码按向下取整，基础速度由调用方传入。
- 效率符文多枚叠加按加法（4 枚为 −20%）：说明列未明确叠加方式，按加法实现，待确认。
- 区域收割、吸附、照明、灌溉装置的范围、取用速率、维持量、补光间隔：未给，不写。
- 研究项说明含“种植装置”，但本组清单没有对应条目，解锁表只列本组四个装置。
- 空白符文、有机废料、祭坛底座的获取与合成配方：未给。
