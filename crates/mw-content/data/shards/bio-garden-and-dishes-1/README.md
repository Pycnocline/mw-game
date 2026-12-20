# bio-garden-and-dishes-1 分片

野生种子袋、野生菜园、各收获物与粉类食材、肉蛋乳与野果、手工炊具与电灶，共 30 项。规则见 `mw_diet::bio_garden_and_dishes_1`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`seed`、`ingredient`、`field`、`cookware`、`machine` |
| `fields.role` | 条目作用：`seed`、`ingredient`、`wild_plant`、`cookware`、`machine` |
| `fields.group` | 食材类别：`grain`、`produce`、`meat_egg`、`dairy` |
| `fields.satiety` | 食材饱足值 |
| `fields.source` | 食材来源；收获物为 `harvest`，其余按说明列 |
| `fields.from` | 粉的原料，只写登记册写明的麦粉与米粉 |
| `fields.traits` | 种子袋性状：`growth`（长势）、`yield`（结实）、`resist`（抗性） |
| `fields.opens_by` | 种子袋打开后作物种类的来源：`region_crop_table` |
| `fields.picks` | 野生菜园每次采摘：`bags` 包数、`item` 种子袋、`table` 区域作物表、`weights` 等权 |
| `fields.provides` | 炊具提供的工序 |
| `fields.consumed` | 炊具是否消耗，只有刀板写明不消耗 |
| `fields.logistics`、`fields.scheduling` | 电灶可接入物流、按订单排产 |

`provisional: true` 的条目：无（登记册说明列未标暂定或提议）。

## 待设计

- 区域作物表的内容与各区域的作物种类：由区域数据提供，本分片不含。
- 麦粒、稻之外的黑麦粉、玉米粉的原料写法，以及磨粉的出粉比例、耗时：登记册未给，未写。
- 生肉、鸡蛋、鲜奶、野果的产出量与周期：登记册只给来源，未给数量，未写。
- 野生菜园采摘后的再生等待：未给。
- 土烤炉、陶锅、铁锅、压榨器、发酵坛是否消耗：登记册未写，未写入。
- 电灶的功率、产能与排产规则：登记册只写“可接入物流并按订单排产”，没有数值。
- 麦、黑麦、稻、玉米与野果可否直接入菜：登记册未限定，接口目前都允许。
