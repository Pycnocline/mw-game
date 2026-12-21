# bio-cls-supply-later-1 分片

醋、各收获物（咖啡豆、茶叶、啤酒花、葡萄、甘蔗、亚麻秆、竹笋、仙人掌果、荧光菇、可可豆、花生、黄瓜、蒜、葱、甜菜、大麦、棉絮、葵籽仁、香草叶）、坚果与柑橘及其树苗、泥炭、草木灰、锯末、木浆、纸、饭盒，共 30 项（类别 supply，阶段 later）。纯数据，无新机制逻辑。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 均为 `supply` |
| `fields.role` | `produce`（收获物与果实）、`sapling`（树苗）、`material`（材料）、`seasoning`（醋）、`container`（饭盒） |
| `fields.group`、`fields.satiety` | 营养类别（`grain`、`produce`）与饱足值，照说明列；调味与“只可作配料”的条目写 `satiety` 并带 `ingredient_only` 或 `category` |
| `fields.edible` | 写 `false` 表示说明列的“不可食用”或“不可直接食用” |
| `fields.source` | 来源：`harvest`（收获物）、`nut_tree`、`citrus_tree` |
| `fields.next`、`mills_into`、`dried_gives`、`juice_gives`、`press_gives`、`uses` | 下游加工与用途，照说明列 |
| `fields.spun_by`、`yarn_per_fiber_milli` | 纺车 `base:spinner`；亚麻出纱量为纤维的 1.5 倍，记 1500 千分件 |
| `fields.placed_light_level`、`fields.extra_on_harvest`、`fields.press_extra_water_eighth` | 荧光菇灯光亮度 6；竹笋收获另得竹竿；仙人掌果压榨另得 1/8 份水 |
| `fields.climate_from`、`climate_to`、`temp_tol`、`main_output` | 树苗适温区间（`cold` 寒、`cool` 凉、`temperate` 温、`warm` 暖、`hot` 炽）、耐温中心与容差、主要产出 |
| `fields.fruit_trait_high_each_harvest` | 结果性状高时每次收获的果实 |
| `fields.made_from`、`made_in`、`byproduct_of`、`cycle_cut_pct`、`fertilizer_equiv_eighth` | 泥炭、草木灰、锯末的来源与数值：泥炭堆肥多放 12 分钟加 1 份水、菇与荧光菇周期缩短 20%；草木灰为 1/8 份肥料的养分 |
| `fields.slots`、`accepts`、`eat_order` | 饭盒 9 格、只装做好的菜品、按格序取用且未吃过的菜优先 |

`provisional: true` 的条目：`base:vinegar`、`base:peat`、`base:ash_plant`、`base:sawdust`、`base:wood_pulp`、`base:paper`、`base:lunch_box`（说明列均写“提议”）。

## 待设计

- 醋的发酵耗时与出量、腌制配方与食谱图鉴的区分规则：未给。
- 各作物的生长窗口、周期、产量：登记册未给（作物数据在其他分片）；两种树苗只给了适温区间与耐温。
- 甘蔗榨汁出糖比例、渣转木浆比例、亚麻籽出油量、荧光涂料配方：未给。
- 泥炭的燃烧数值：归电力类确认；纸的下游（数据卡、鉴定记录）：交研究类确认。
- 荧光菇磨粉的物品 id、竹竿、植物油、木屑的 id：未给，用文字键。
- 锯末的“纤维分解菌”机制、木浆压纸的耗水与耗时：未给。
- 饭盒的堆叠、耐久与进食速度：未给。
- 所有配方（`fields.recipes`）：登记册未给，没有编造。
