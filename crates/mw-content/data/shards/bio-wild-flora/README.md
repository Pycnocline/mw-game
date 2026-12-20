# bio-wild-flora 分片

野生浆果丛、野生纤维草、纤维草作物与种子、绳、树脂、胶，以及刮刀、移栽铲、镰刀，共 10 项。规则见 `mw_crops::bio_wild_flora`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`crop`、`seed`、`field`、`supply`、`tool` |
| `fields.role` | 条目作用：`crop`、`seed`、`wild_plant`、`supply`、`tool` |
| `fields.window` | 作物气候窗口：`temp`、`humid` 为中心带，`*_tol` 为容差（温度 0 寒至 4 炽，湿度 0 干至 2 湿） |
| `fields.yield` | 野生植物每次采摘的 `[物品, 数量]` |
| `fields.regen_ms` | 采后再生等待，毫秒，按游戏时间计 |
| `fields.dig_tool`、`dig_result` | 用移栽铲挖回后得到的种子袋，性状固定为长势 2、结实 2、抗性 2 |
| `fields.recipes` | 配方，`inputs`、`outputs` 为 `[物品, 数量]`，`machine` 为所需机器；耗时登记册未给，未写 |

`provisional: true` 的条目：`base:crop_fiber`（登记册只给窗口，产量与阶段未定）、`base:rope`、`base:glue`（3 份纤维成 1 份绳、1 份树脂成 1 份胶，来自设计文档提案，登记册未给数量）。

## 待设计

- 野生纤维草“偶得种子”的概率：登记册未给，规则未提供种子掉落接口。
- 纤维草作物的阶段数、每阶段时长、基础千分件：未给，作物行未写入。
- 绳、胶配方的耗时：未给。
- 野生浆果丛与纤维草各自出现的气候窗口：由区域野生植物表提供，本分片不含。
- 树脂取得（刮刀每次 1/2 份、20 分钟）属树脂藤条目，不在本分片。
