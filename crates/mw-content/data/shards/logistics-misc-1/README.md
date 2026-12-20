# logistics-misc-1 分片

物流零散条目 1/3，共 44 项：接驳片与过滤卡、同频箱罐与跨区中继、调度台与挂线、单品库与单液库及其升级件、相关主件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类 |
| `fields.max_per_cell`、`period_ms`、`items_per_period`、`ml_per_period` | 接驳格最多 6 片；物品接驳片每 500 毫秒搬最多 4 件，流体接驳片每 500 毫秒搬最多 500 毫升 |
| `fields.modes`、`max_entries`、`insert_into` | 过滤卡 9 项白名单或黑名单，可插入接驳片、面件与线槽的物品面、流体面 |
| `fields.slots`、`capacity_ml`、`code_digits`、`shared_inventory_by_code` | 同频箱 18 格、同频罐 16,000 毫升，三位频码共享一份库存 |
| `fields.zones_required`、`per_zone`、`serves` | 跨区中继需两个区域各放一个 |
| `fields.items_per_s`、`fluid_ml_per_s`、`taps_max` | 调度台每秒最多搬 128 件或 16,000 毫升，一台最多 16 个接头 |
| `fields.carries`、`max_cells` | 挂线只传指令，总长不超过 64 格 |
| `fields.capacity_items`、`capacity_ml`（单品库、单液库） | 一级 32,000 件、256,000 毫升，每级乘 4，t0 至 t7 |
| `fields.from_tier`、`to_tier`、`in_place`、`keeps_contents` | 升级件整机原位升一级，内容保留（t0 至 t6） |
| `fields.part`、`used_by` | 主件与用途的对应 |

规则见 `mw_logistics::logistics_misc_1`。

## 待设计

- 配方：说明列没有给出任何配方、耗时或所需机器，本分片不含 `fields.recipes`；“海量存储核随能级叠加”的叠加方式也没有给出。
- 同一接驳格 6 片之间如何分摊：说明列只写“最多 6 片”，代码按每片各自每 500 毫秒搬一次处理，待确认。
- 流体接驳片同格的片数上限：说明列未写。
- 同频箱每格堆叠上限、频码冲突与改码规则：没有给出，代码由调用方传入堆叠上限。
- 跨区中继的“属 I4”含义、连通距离与耗能：说明列没有展开。
- 调度台的程序图格式、指令集与一秒窗口的对齐方式：没有给出，代码按整秒游戏时间分窗。
- 挂线的“总长”计法（路径长还是格数）：没有给出，代码按格数。
- 单品库、单液库的外观与溢出处理（溢出销毁件由其他分组负责）。
- 过滤卡在线槽上的处理结论（说明列指向设计文档第 12 节第 4 条）：未在本组展开。
