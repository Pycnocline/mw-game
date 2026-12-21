# bio-cls-supply-later-2 分片

菇、糖枫与巨杉树苗、枫糖浆、浓肥、骨粉、王浆、花粉团、鲜鱼、配合饲料、麸皮、皮、羽毛、奶油、黄油、奶酪、纱线、布，共 18 项（类别 supply，阶段 later）。纯数据，无新机制逻辑。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 均为 `supply` |
| `fields.role` | `produce`（菇）、`sapling`（树苗）、`material`（材料）、`fertilizer`、`feed`、`dairy`（乳品）；鲜鱼为 `produce` |
| `fields.group`、`fields.satiety` | 营养类别（`produce`、`meat_egg`、`dairy`）与饱足值，照说明列 |
| `fields.source`、`also_wild_patch` | 来源；菇另可在野外菌丛采 |
| `fields.climate_from`、`climate_to`、`temp_tol`、`main_output` | 树苗适温区间（`cold` 寒、`cool` 凉、`temperate` 温）、耐温中心与容差、主要产出；糖枫另有 `tap_attachment`（汁嘴）与 `continuous_ooze`；巨杉另有 `needs_humid`、`volume_trait_base_high`、`growth_slow` |
| `fields.from`、`made_in`、`method` | 原料、加工工位与工序（搅乳桶 `base:cookware_churn`、发酵坛 `base:cookware_ferment_jar`） |
| `fields.sap_ratio`、`yield_portions` | 枫糖浆：4 份枫汁得 1 份 |
| `fields.unit_quarter`、`nutrient`、`made_from` | 浓肥：1/4 份加 50 点养分，由肥料与骨粉合成 |
| `fields.base_milli`、`hive_cycle_extra_milli` | 王浆基础 100 千分件；花粉团蜂箱每周期附带 200 千分件 |
| `fields.replaces_forage`、`per`、`livestock_cycle_cut_pct` | 配合饲料：1 份代替 2 份草料，家畜周期缩短 10% |
| `fields.byproduct_of`、`sources`、`uses`、`upgrades` | 副产物来源、淘汰家畜与模拟舱骨片等来源、下游用途 |
| `fields.made_by` | 纺车 `base:spinner`、织布机 `base:loom` |

`provisional: true` 的条目：`base:fertilizer_rich`、`base:feed_mix`（说明列均写“提议”）。

## 待设计

- 两种树苗的生长周期、材积与产量具体数值：登记册只给定性描述（“材积性状基础值高，生长慢”），未写数值。
- 汁嘴的物品 id、枫汁的渗出速率与枫汁 id：未给，用文字键。
- 蜂箱的整体产出周期、驯化剂与延寿模块的配方：未给；王浆、花粉团只写了说明列中的数量。
- 骨粉、麸皮、皮、羽毛的产出量与概率：未给。
- 搅乳桶静置与搅拌、发酵坛凝成的耗时与出量：未给。
- 纱线与布的纺织出量、绒毛的物品 id：未给；布的下游（过滤、绷带、旗帜）归材料类消费。
- 鲜鱼的获取方式：说明列只写食材属性，未写来源。
- 所有配方（`fields.recipes`）：登记册未给，没有编造。
