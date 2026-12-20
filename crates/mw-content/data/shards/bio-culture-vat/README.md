# bio-culture-vat 分片

发酵缸、培养箱、培养罐（控制器、外壳、三种口）、四种菌种及相关物料，共 17 项。规则见 `mw_culture::bio_culture_vat`，培养与结算复用 `mw_culture::Vat`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别 |
| `fields.role` | 条目作用：`hand_vat`、`incubator`、`vat_controller`、`vat_shell`、`vat_port`、`strain`、`supply`、`fluid` |
| `fields.optimal_temp` | 菌种最适温度带：2 温、3 暖（0 寒、1 凉、4 炽） |
| `fields.recipes` | 配方。`inputs` 为 `[物品, 数量]`；`outputs_milli` 为千分件（1000 即 1 份）；`ms` 为每组时长；`partial` 为按吻合度只处理一部分、其余退回的输入；`machine` 为培养罐或发酵缸（发酵缸时长为 4 倍）；培养箱配方的 `unit: quarter` 表示数量以 1/4 份计 |
| `fields.hand_time_x`、`temperature`、`colony_multiplier` | 发酵缸：时长倍数 4、温度取区域气候、无菌群倍率 |
| `fields.base_power_w`、`shift_power_w`、`group_colony`、`colony_cap`、`strain_slots` | 培养罐控制器：基础功率每秒 16、一个菌种位；偏离区域气候每档加 8、每组 40 菌群、上限 160（后三项取自设计文档） |
| `fields.port`、`inputs`、`outputs` | 培养罐口的类型与可通过的物品 |
| `fields.accompany_micro`、`trace_micro` | 1 份浸出渣含伴生、痕量各 60 微份 |

`provisional: true` 的条目：四种菌种与培养罐控制器。登记册只给了菌种的最适温度和转化方向；每组输入产出与时长、菌群与功率细则取自设计文档 `docs/design/bio/culture-vat.md`，其状态为提案。

## 待设计

- 浸出得到的“主金属碎粉”随尾砂成分而定，规则里以占位标识 `base:fines_main` 记账，由接线按尾砂成分换算为具体金属。
- 流体口的“尾砂浆”没有登记标识，口字段未列。
- 培养罐外壳规格、结构拼装与各口的数量限制：登记册只写“决定罐体规格”，规则未提供。
- 外壳、口、控制器、发酵缸的合成配方：未给。
- 培养基、乙醇的下游消耗（培育槽、模拟舱等）：不在本分片。
- 果泥由浆果压榨、生物质来源：登记册未给配方。
