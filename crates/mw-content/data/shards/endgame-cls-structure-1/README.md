# endgame-cls-structure-1 分片

天体解析炉与恒星熔炉的结构件，共 45 项（登记册 25 条展开），全部是方块（class `structure`）。规则见 `mw_endgame::endgame_cls_structure_1`；批次、燃烧与升级沿用 `resolver`、`star_core`、`star_forge`、`star_upgrades`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；控制器、外壳、能量口为结构等级 3 到 7，环为部件级 1 到 3，环段为环序号 |
| `provisional` | 总览屏与终局合成舱说明列写“提议”，为 true，其余 false |
| `fields.structure` | 所属结构：`resolver`、`star_forge`、`endgame` |
| `fields.role` | 结构内角色：controller、shell、ring、port、machine、core、socket、bay |
| `fields.structure_level` | 解析炉等级，不低于样本等级才能处理；外壳必须与控制器一致 |
| `fields.ring` / `ring_level` | 解析炉环的种类与级别；0 级即不安装 |
| `fields.samples_per_batch` | 压缩环：同时处理的样本数 = 环级 |
| `fields.base_batch_ms` / `batch_ms` | 时滞环：每批时长 600 秒 ÷ (1 + 时滞环级)，毫秒 |
| `fields.yield_permille` | 稳定环：产出率 70% + 10% × 稳定环级，千分比 |
| `fields.fluid` / `ml_per_batch` | 工质入口 20,000 升（毫升计 20000）；高温工质出口 16,000 升 |
| `fields.base_power_per_s` / `power_terms` | 能量口：运行功率每秒 1,000 × (1 + c + t + s) |
| `fields.base_temp` / `temp_per_level` | 恒星核心：核温 5,000 + 2,000 × k |
| `fields.module_slots` / `holds_bays` | 每环 2 个模块位；一个底座装一个舱 |
| `fields.parallel_per_k` / `min_burn_level` | 舱的并行系数与最低燃烧档 |
| `fields.requires_license` | 终局合成舱需要的升级节点 |
| `fields.destination` | 热锭出口只能送入冷却位 |

无 `fields.recipes`：说明列没有给出任何配方的输入数量与耗时。

## 待设计

- 解析炉能量口的等级与供电速率上限、与结构等级的对应：说明列只给运行功率公式，`rate_cap` 为 `pending`。
- 高温工质冷却器的冷却比例与耗能、高温工质发电机的发电量（归电力类）：只给作用，数值 `pending`。
- 总览屏的版面、报警灯接口，与电力篇监控共用的读数接口：只给要显示的内容；`overview` 只汇总读数。
- 恒星熔炉“高温冶炼配方”“等离子配方”“最终材料配方”的内容、各舱的配方时长与温度：未给，由配方分片提供。
- 终局合成舱、总览屏为提议项，未拍板前不应开放。
- 恒星核心外壳的耐热与“约束”机制、环形骨架（later 分片）如何决定环位：未给。
- 熔炉能量口（later 分片）与解析炉能量口一样未给速率。
- 燃料可烧时长按 `Core::burn` 的欠账规则算（比“库存 ÷ 速率”多不足一份的余量），界面如需显示整数分钟需确认取整方式。

## 接线时需要

- 方块登记（贴图、模型、方块状态）与结构成形层：把区域内方块标识交给 `assemble_resolver`；环块序号交给 `ring_count`，底座与舱数交给 `fit_modules`。
- 库存与端口：产物出口用 `check_output`；样本入口、工质入口按 `Resolver::start` 的 `Intake` 填；热锭出口调 `route_hot_ingot`。
- 存档：`save_core`/`load_core`，以及 `Resolver::save`、`Forge` 订单。
- 总览屏：每次刷新调 `overview`。
