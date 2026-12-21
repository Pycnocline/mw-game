# bio-cls-seed-later 分片

后期二十种作物的种子袋（咖啡至菇），共 20 项。规则见 `mw_crops::bio_cls_seed_later`，种下后的生长、杂交、性状沿用 `mw_crops` 已有的 `Plot`、`try_cross`、`Traits`。对应作物行见 `bio-cls-crop-later` 分片。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 均为 `seed` |
| `fields.crop` | 种下后得到的作物，`base:crop_<键>` |
| `fields.trait_max`、`fields.traits` | 袋上携带的三项性状 `growth`（长势）、`fruit`（结实）、`resist`（抗性），上限 15 |
| `fields.source` | 获得来源标签：`wild_garden` 野生菜园偶得，`seed_extractor` 取种机取得，`grass_cut` 割草偶得 |

来源分两类：咖啡、茶、啤酒花、葡萄、甘蔗、亚麻、竹、仙人掌、荧光菇、可可、花生、黄瓜、蒜（13 种）为野生菜园或取种机；葱、甜菜、大麦、棉、葵籽、香草、菇（7 种）为割草或野生菜园。

`provisional: true` 的条目：无（登记册对种子未标暂定或提议）。

## 待设计

- 各来源的掉落概率（野生菜园、割草）：登记册只写“偶得”，未给数值，规则不含掉落接口。
- 取种机：其条目 id、取种所需输入、耗时、产出数量与性状都未给，`fields.recipes` 未写。
- 野生菜园与割草得到的种子袋初始性状：登记册未给（`bio-wild-flora` 的移栽铲固定为 2/2/2，本组未沿用）。
- 种子袋在作物收获时是否回种、一次收获回多少：未给。
