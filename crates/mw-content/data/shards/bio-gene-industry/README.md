# bio-gene-industry 分片

工业蜂场与五种模块、定向诱变舱、模板刻录台、培育槽，以及品系模板、数据卡、诱变剂、废培养液，共 13 项。规则见 `mw_genome::bio_gene_industry`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 登记册类别与条目作用 |
| `fields.hives`、`fields.module_slots`、`fields.power_per_s` | 蜂场的蜂箱数、模块位数、基础功率（每秒）；模块与机器的 `power_per_s` 为追加或运行功率 |
| `fields.module` | 模块种类：`yield`、`life`、`temp`、`humid`、`loop` |
| `fields.cap`、`fields.cap_group`、`fields.group_cap` | 单种数量上限；调温与调湿共用 `temp_humid` 组，合计上限 `group_cap` |
| `fields.yield_bonus`、`fields.life_mult`、`fields.band_shift` | 增产加成、寿命倍数、温湿度带平移档数 |
| `fields.on_expiry` | 循环模块在寿命归零后留下的母蜂与雄蜂数，并立即开始下一代 |
| `fields.inputs_roles` | 诱变舱放入的母蜂与雄蜂（物品标识未在登记册给出，故按角色记） |
| `fields.guaranteed_mutation` | 诱变舱满时间必定突变 |
| `fields.medium_count`、`fields.keeps` | 培育槽每次培养基份数；模板不消耗 |
| `fields.byproduct` | 培育槽副产物：`quarters` 为 1/4 份个数，`reserve_output` 表示需预留输出空间 |
| `fields.recipes` | 配方：`inputs` 为 `[物品, 数量]`，`ms` 为耗时毫秒，`machine` 为机器；其中模板为“保留”，不消耗 |

`provisional: true` 的条目：无（登记册说明列未标暂定或提议）。

## 待设计

- 增产加成 +40 的单位（百分点、千分件还是个数）：登记册只写 +40，规则按整数原值累加。
- 调温、调湿多个模块是否逐档叠加：规则暂按每个模块平移一档、方向由调用方选定；登记册未写方向与叠加方式。
- 培养基物品标识、母蜂与雄蜂的物品标识：登记册没有单列，配方里未写。
- 诱变剂的配比、尾砂与提取液的调配配方：登记册只给来源描述，没有数量与耗时。
- 数据卡已有其他内容时能否再存模板：规则暂只允许写入空卡。
- 刻录台的功率与耗时、培养基与废培养液的流体单位换算：未给。
- 工业蜂场的产出基数与蜂寿命基数：由蜂种数据提供，本分片不含。
