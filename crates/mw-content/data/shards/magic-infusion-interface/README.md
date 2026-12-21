# magic-infusion-interface 分片

三级注谐台、普通与加固谐罐、三级注谐台框架，共 8 项。没有暂定或提议的数值，没有 `provisional` 条目。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.supply` | 注谐台 | 供料方式：手摆谐罐、供料口加管道、存储网络 |
| `fields.rate_per_s` | 一、二级注谐台 | 每秒供料 5、10 谐 |
| `fields.automation` / `full_auto` | 三级注谐台 | 与机械臂全自动运行，没有速率数值 |
| `fields.capacity` / `kinds_per_tank` | 谐罐 | 容量 64 或 256，一罐一种谐质 |
| `fields.rate_same_as` | 加固谐罐 | 进出速率同普通罐 |
| `fields.decor` / `changes_function` | 框架 | 外观件，不改变功能 |

规则见 `mw_magic::magic_infusion_interface`：`Tank` 一罐一种谐质、倒空后可换；`Feeder` 按档位速率从罐里给 `Infusion` 供料，只取注谐仍缺的谐质。

## 待设计

- 三级注谐台的供料速率与存储网络、机械臂的接口：说明列未给数值，`table_rate(3)` 为 `None`。
- 谐罐的进出速率：说明列只写“加固罐同普通罐”，普通罐速率未给，没有编造。
- 一级注谐台“手摆谐罐”能同时摆几只罐、罐里谐质不够时是否自动换罐：未给。
- 一、二级的稳定度要求、可注谐的物品清单与注谐总耗时：不在本分组，未给。
- 框架的外观与尺寸：属于方块登记与模型，不在本任务。
