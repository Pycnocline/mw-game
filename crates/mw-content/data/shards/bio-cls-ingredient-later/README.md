# bio-cls-ingredient-later 分片

咖啡粉、干茶叶、可可粉、巧克力、葡萄干、豆腐、冰屑、大麦粉、糖、盐、香草料、辣椒料，共 12 项（类别 ingredient，阶段 later）。纯数据，无新机制逻辑。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` / `fields.role` | 均为 `ingredient` |
| `fields.group` | 营养类别：`grain`、`produce`、`meat_egg`；说明列写“不计营养类别”的条目不写此字段，并带 `counts_nutrition: false` |
| `fields.category` | 无营养类别的配料用途：`drink`（饮品）、`dessert`（甜品）、`cooling`（冷却）、`sweet`（甜味）、`seasoning`（调味） |
| `fields.satiety` | 饱足值，照说明列 |
| `fields.from` | 原料：单个 id 或原料列表（糖：甜菜、枫糖浆；盐：盐水蒸发，来源归矿物与流体类） |
| `fields.made_in` | 加工工位：石磨 `base:cookware_quern`、晾晒架 `base:drying_rack` |
| `fields.recipe_hint` | 说明列写明的配料份数（巧克力：1 糖 + 1 可可粉；豆腐：2 份豆磨浆 + 盐），不是正式配方 |
| `fields.brew_main`、`uses`、`optional_for`、`consumable_for` | 下游用途：冲泡主料、可冲热可可、可选配料、“冻”工艺耗材 |
| `fields.sources` | 冰屑来源：霜晶蜂巢离心、寒带区域采冰磨碎 |

`provisional: true` 的条目：`base:salt`（提议）、`base:spice_chili`（提议）。

## 待设计

- 石磨、晾晒架的耗时与出粉、出量比例：未给。
- 豆磨浆的物品 id、豆腐的煮凝耗时、盐的用量以外的单位：未给，`recipe_hint` 里的豆磨浆用文字键。
- 辣椒的物品 id 与辣椒料所属营养类别：未给；盐的蒸发配方与耗时归矿物与流体类。
- 冰屑的采冰区域列表、离心产量：未给。
- 所有配方（`fields.recipes`）：登记册未给，没有编造。
