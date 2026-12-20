# power-waste-to-power 分片

废料焚烧 9 项：焚烧炉、大型焚烧炉控制器与内衬，秸秆、焦油渣、塑料边角、废溶剂，灰与耐火砖。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.role` | `incinerator`、`controller`、`liner`、`byproduct`、`lining` |
| `fields.output_cap`、`output_cap_per_port`、`efficiency_pct` | 焚烧炉输出上限（单位/秒）；大型为每个发电口的上限；效率百分比 |
| `fields.accepts` | `combustible_waste`：只接受带可燃标记的废料 |
| `fields.solids_per_ash`、`ash_item` | 每燃烧多少份固体废料出 1 份灰，与灰的 id |
| `fields.liner`、`material` | 大型控制器所配内衬；内衬用耐火砖 |
| `fields.combustible`、`heat`、`heat_per` | 可燃废料的热值（单位），对应 1 份或 100 毫升 |
| `fields.recipes` | 每种废料在两台设备上的燃烧配方：输入量为 `heat_per`，`energy_units` 为热值 × 效率；`per` 为 `portion` 或 `100_ml` |
| `fields.uses`、`used_by` | 灰的用途（肥料、建材）；耐火砖用在哪些条目 |

规则见 `mw_reactor::power_waste_to_power`。

## 暂定

没有条目标 `provisional`：Issue 说明列没有“暂定”或“提议”的数值。设计文档 `docs/design/power/waste-to-power.md` 状态为提案。

## 待设计

- 大型焚烧炉控制器的发电口个数：说明列只给每个发电口 270，规则按调用方传入的口数计算，数据不含口数。
- 焚烧炉与内衬的合成配方（机壳、耐火砖、驱动件的数量）：Issue 未给出数量，没有编造，因此没有合成配方。
- 木屑（热值 50/份）出现在设计文档但不在本分片预期清单里，未登记。
- 灰仓容量与“灰仓满”暂停：灰的预留空间由调用方的输出口规则（0004 默认保护输出）处理，规则只返回出灰份数与累计计数。
- 灰在肥料、建材上的具体配方：属于农业与建材分片。
- 焚烧溢出（“送焚烧炉”选项）：属于接线，本分片不含。
