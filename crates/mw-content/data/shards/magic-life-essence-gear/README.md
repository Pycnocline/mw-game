# magic-life-essence-gear 分片

谐织盔甲四部位五级、灌质钢工具四种两级、灌质修复剂、灌质钢锭，共 30 项。规则见 `mw_gear::magic_life_essence_gear`，工具磨损复用 `ToolState`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位 |
| `provisional` | 本组说明列没有“暂定”“提议”，全部为 false |
| `fields.slot` | 盔甲部位：helmet、chest、legs、boots |
| `fields.module_slots` | 模块位数，均为 2 |
| `fields.negative_status` | 不附带负面状态，为 false |
| `fields.protection` | 防护值，为 `pending` 表示登记册没给 |
| `fields.tool` | 灌质工具种类 |
| `fields.durability` | 灌质钢工具耐久 |
| `fields.auto_repair_ml_per_point` / `repair_per_use` | 账户余量够时，每次使用后扣的毫升数与修复点数 |
| `fields.source` | 修复所用的生质来源：生质账户 |
| `fields.repairs` / `at` | 灌质修复剂修理“待修”工具，在工作台 |
| `fields.from` / `infuse_ml` / `ingots` | 灌质钢锭：1 块钢锭灌注 500 毫升生质 |

无 `fields.recipes`：说明列没有给出任何配方的输入数量与耗时。

## 待设计

- 谐织盔甲的防护数值、各级差别、模块种类，以及谐织材料与合成配方：说明列只写“防护、2 个模块位”，不写数值；数据里 `protection` 记为 pending。
- 灌质钢工具的效率、硬度、握柄等性能：只给了耐久 1000，其余未给；二级与三级耐久相同，说明列未区分二、三级差别。
- “待修”状态：按 `ToolState` 的损坏（磨损达上限）实现；损坏的工具不自动修复，由灌质修复剂在工作台修理。修复剂每份恢复量、消耗量未给，不实现。
- 一次使用的磨损量由宿主传入；“每次使用后修复 1 点”在使用磨损之后结算，用后损坏则不修。
- 灌质钢锭的灌注机器、耗时、钢锭的灌注装置：未给。
