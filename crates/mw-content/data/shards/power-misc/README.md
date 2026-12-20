# power-misc 分片

读数牌、信息屏、阈值开关、二级与三级光伏板，共 5 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`monitor`（监视类）、`machine`（光伏板） |
| `fields.readings` / `fields.attach` / `fields.unlock` | 读数牌显示的读数个数、可贴的对象、解锁条件（随首台发电机） |
| `fields.tileable` / `fields.source` / `fields.multi_object` / `fields.multi_reading` | 信息屏可拼接，从基地对象列表挑多个对象的多个读数 |
| `fields.thresholds` / `fields.hysteresis` / `fields.output` | 阈值开关的上下阈值、带回差、输出控制信号 |
| `fields.peak_per_s` | 光伏板峰值输出，单位/秒 |
| `fields.compose` | 合成来源：4 块低一级板加控制板 |

规则见 `mw_power::power_misc`：读数牌只有一个读数；信息屏按挑选顺序列出（对象，读数）；阈值开关读数严格高于上阈值时输出、严格低于下阈值时撤销、两者之间保持原状；光伏板峰值二级 24、三级 96 单位/秒（4 块低一级板之和）。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 光伏板合成配方里的控制板能级与个数：Issue 只写“加控制板”，没有编造，因此没有 `fields.recipes`，只记 `compose`。
- 阈值开关输出的极性（高于上阈值时通还是断）与输出信号的接线：说明列未给，当前按“高于上阈值输出”实现。
- 读数种类清单（读数牌、信息屏可选的读数）：未给，规则里读数用数字编号占位。
- 信息屏的拼接规格与最大行数：未给数值。
- 光伏板的日照曲线与遮挡：属于已有光伏结算，本分片只登记峰值。
