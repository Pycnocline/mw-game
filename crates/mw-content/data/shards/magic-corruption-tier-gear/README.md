# magic-corruption-tier-gear 分片

游离谐、蚀钢镐/斧/铲（四、五级）与蚀钢锭，共 8 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类：`essence`、`gear`、`component` |
| `fields.storable`、`transportable`、`uses`、`affects_player` | 游离谐可储存、可运输、用途（终局材料、燃料）、不作用于玩家 |
| `fields.shape` | 工具形状：`pickaxe`、`axe`、`shovel` |
| `fields.chain_limit`、`extra_wear_per_block` | 连锁采掘最多格数；每格多耗的耐久 |
| `fields.produced_by`、`stability` | 蚀钢锭由注谐产出；所需稳定度 |
| `fields.byproduct` | 每个蚀钢锭副产的内容 id 与数量 |

规则见 `mw_gear::magic_corruption_tier_gear`。

## 暂定

没有条目标 `provisional`：说明列没有“暂定”或“提议”。

## 待设计

- 四级与五级的差别（硬度、效率、耐久）：说明列两级相同，没给数值，没有编造。
- “每格多耗 1 耐久”是否含起点那一格：规则取含起点（每格都多耗 1）；每格普通耗损由调用方传入。
- 连锁的方向、“同类方块”的判定与相邻定义（面邻或含棱角）：由调用方给相邻总数。
- 蚀钢锭的注谐配方、材料与谐质清单：没给，没有 `recipes`。
- 工具的合成配方与部件：没给。
- 游离谐作终局材料与燃料的具体数值：没给。
