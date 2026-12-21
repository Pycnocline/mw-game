# magic-wand-industrial-assembly 分片

充谐台、棒身车床、三级谐导棒与端帽、五种棒身、棒头位与三种棒头、研究项与空白棒头，共 19 项。规则见 `mw_gear::magic_wand_industrial_assembly`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` / `fields.tier_range` | 单一档位写 `tier`，区间（t0-t3）写 `tier_range` |
| `provisional` | 说明列写“提议”的条目为 true（棒头位、三种棒头） |
| `fields.charge_per_s` / `source` / `alt_source` | 充谐台每秒补入量、来源、电补“流”的方式 |
| `fields.capacity_each_base` / `bases` / `cap` | 谐导棒每种基谐容量、四基谐键名、对应端帽 |
| `fields.assembled_from` / `board_tier_equal` / `machine` | 端帽用板与同级控制板由组装机装成 |
| `fields.made_by` / `from` / `affects` | 棒身由车床从杆加工，只影响外观与耐久 |
| `fields.per_wand` / `action_cost_from` | 棒头位数与动作耗谐来源 |
| `fields.cost_base` / `cost` | 棒头单次动作的基谐与数量 |
| `fields.repair_durability` / `growth_stages` / `radius` | 各棒头的效果量 |
| `fields.unlocks` | 研究项解锁内容 |
| `fields.made_by` / `engraved_into` | 空白棒头由压机冲压，刻入后成各类棒头 |

无配方：说明列没有给出任何输入数量、输出数量、耗时。

## 待设计

- 电补“流”的速率与换算（每度电补多少流）：未给，不写，规则只实现谐罐路径。
- 棒身的耐久数值、各金属之间的差别、外观：说明列只说“影响外观与耐久”，未给。
- 车床加工棒身的耗时与杆的用量，以及“复用通用车床”的接法：未给。
- 端帽、棒头、空白棒头的输入材料与数量、耗时：未给；“同级控制板”的档位按“与板同档”实现。
- 棒头位已有棒头时的更换方式：按“先取下再装”实现，说明列未写。
- 基谐键名按 刚、流、炽、蚀 取 `rigid`、`flow`、`heat`、`decay`，与 mw-magic 的键一致，本包不依赖它。
- 充谐台每秒 10 的取整：规则按整段时间向下取整；分段调用会丢余数，宿主应按整段时间调用。
- 谐导棒耗谐之外的使用条件（冷却、距离判定等）：未给。
