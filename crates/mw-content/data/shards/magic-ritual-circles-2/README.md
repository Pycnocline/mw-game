# magic-ritual-circles-2 分片

采集基料、浓缩修饰、两种药剂、药草束与十二种纯装饰方块，共 17 项。规则见 `mw_rites::magic_ritual_circles_2`；熬釜容量沿用 `mw_rites::add_mod` 的 6 点。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；装饰为 t0 |
| `provisional` | 说明列写“提议”的条目为 true（浓缩修饰） |
| `fields.points` | 基料、修饰占熬釜点数 |
| `fields.potion` | 基料对应药剂 |
| `fields.gather_time_pct_delta` | 采集药效：手工采集耗时百分点变化 |
| `fields.bottles_per_brew` | 浓缩修饰：一次出瓶数 |
| `fields.family` | 药剂类别：工作效率 |
| `fields.origin` / `used_for` | 药草束来源类别与用途 |
| `fields.functional` | 装饰是否有功能，均为 false |
| `fields.dyeable_by_material` | 说明列写“同质材可染色” |
| `fields.glow_only` | 仅发光 |
| `fields.counts_for_circle` | 刻纹地面不参与法阵判定，法阵只认法阵刻线 |

无配方：说明列没有给出任何输入、输出、耗时。

## 待设计

- 药草束的农业来源与配方由农业类登记，本组不写；基料与药草束的换算比例未给。
- 浓缩修饰能否重复使用：未说明，按“有则出 2 瓶、不叠加”实现。
- 采集药剂 −20% 的取整方式未说明，按向上取整。
- 采集、巧手药剂的时长、强度基数：未给。
- 谐纹灯、谐纹吊灯的发光亮度，装饰方块的染色色表、合成配方：未给。
- 谐纹吊灯说明只写“仅发光”，没写可染色，数据里不写染色字段。
