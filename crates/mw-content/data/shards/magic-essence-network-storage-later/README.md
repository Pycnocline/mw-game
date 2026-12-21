# magic-essence-network-storage-later 分片

谐质泵、导入口、导出口、析谐样板、便携谐质终端、自动谐工作台，共 6 项，均为“提议”数值（`provisional`）。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.class` / `name` | 全部 | 登记册的类与中文名 |
| `fields.rate_per_s` | 泵、导入口、导出口 | 每秒至多 20 谐 |
| `fields.direction` / `keeps_segment_limit` / `keeps_full_rule` | 泵 | 沿箭头方向推送；不改变逐段限速与满仓规则 |
| `fields.whitelist` / `keep_amount_settable` | 导入口 | 按白名单抽取；可设保留量 |
| `fields.target_amount_settable` | 导出口 | 放到设定目标量为止 |
| `fields.records` / `auto_order_on_shortage` / `source` | 析谐样板 | 记录“对某物品析谐”；网络缺谐质时对库存废料自动下单 |
| `fields.hand_held` / `range_blocks` / `energy` / `abilities` | 便携终端 | 手持，64 格内读存量、预览缺口、下单，不耗能 |
| `fields.uses_pattern` / `essence_from` / `on_shortage` | 自动谐工作台 | 按样板，谐质取自供给口，缺项暂停并说明 |

规则见 `mw_magic::magic_essence_network_storage_later`：`Meter`（每秒 20 谐限速，零头留存）、`Pump`、`ImportPort`、`ExportPort`、`ExtractPattern` 与 `plan_extract`、`PortableTerminal`、`AutoBench`。网络、元件与供给口沿用 `magic_essence_network_storage` 的 `Network`、`SupplyPort`。

## 待设计

- 所有条目的配方、材料与耗时：说明列未给，`fields.recipes` 未写，没有编造。
- 泵“逐段限速与满仓规则”的具体数值与管道段模型：依赖在途的管道接口（Issue 中的 #403），当前主线没有谐质管道类型，规则以 `segment_room`、`dest_free` 两个入参代替，接线时由管道实现提供。
- 析谐样板每件废料析出的谐质、哪些物品算“废料”、多个样板的优先级：未给；规则按样板顺序、每种缺口取第一个能析出且库存够的样板。
- 便携终端 64 格按直线距离还是按区块距离、跨维度是否可用：未给；规则按三维直线距离，范围外一律读不到、不可下单。
- 自动谐工作台“按样板”的样板格式（普通谐工作台配方的样板）、产物件数与速度：未给。
- 导入口、导出口对多个相邻谐罐的取舍顺序：未给，规则一次只处理调用方指定的一个罐。
- 接线时需要：物品与方块登记（泵、导入口、导出口、工作台为方块，样板、终端为物品）、与谐罐的相邻判定、白名单、保留量、目标量的界面、管道网络提供 `segment_room`、终端界面与范围判断。
