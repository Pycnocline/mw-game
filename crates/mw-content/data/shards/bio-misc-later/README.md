# bio-misc-later 分片

温室林木槽与果木槽、肉畜、四种流体、四种手工炊具、四种菌种，共 16 项（阶段 later）。规则在 `mw_crops::bio_misc_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.max_plants`、`one_species`、`fruit_trees_only`、`yields`、`keeps_sapling` | 树槽：一槽一种、最多 16 株、产物种类；收获后树苗保留 |
| `fields.periodic_product`、`cull` | 肉畜无周期产物；成年淘汰所得（物品、件数） |
| `fields.becomes`、`stage`、`pen_required` | 野生肉畜圈入饲养栏后成为成年肉畜 |
| `fields.biomass_amount_pct` | 培养菌用蛋白液作底料时，用量是生物质的百分之几 |
| `fields.fertilizer_per_unit` | 1 份液肥折几份肥料 |
| `fields.processes`、`per_use`、`consumed`、`steps`、`turns`、`into` | 炊具提供的工序、每次耗材、加工链 |
| `fields.optimal_temp`、`in_slot`、`consumed` | 菌种最适温度带（暖 3、温 2）、放菌种位、不消耗 |
| `fields.inputs`、`inputs_any`、`output`、`byproduct` | 菌种转化的原料与产物（`inputs_any` 任选其一） |

`provisional: true`：说明列写“提议”的条目。

## 待设计

- 树槽每株产出数量、生长周期与耗水耗肥：登记册未给。哪些树算果木由接线层告知规则。
- 肉畜的繁殖与成长时长沿用其他家畜，由接线层套用。
- 菌种的份量、耗时与发酵缸配方：未给，没有写 `recipes`。
- 乳酸菌产物写“奶酪凝乳”，登记里没有凝乳标识，暂用 `base:cheese`。
- 肉蛋液化的设备与出量、榨油出量、磨粉与麸皮出量、搅乳耗时：未给。
- 植物油能否作工业润滑与燃料，由工业类确认。
