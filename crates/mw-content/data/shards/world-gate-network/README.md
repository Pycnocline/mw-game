# world-gate-network 分片

跃迁门网络内容 13 项：框架、控制器、拨号台、能量口、物流口、只收货开关、通过区、地址簿、门格材料、门套 4 件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.dial_secs`、`open_base_energy`、`open_energy_per_segment` | 控制器：拨号 5 秒，开门能量 2,000 + 1,000 × 航段数 |
| `fields.payer`、`reserve_per_s` | 能量口：主叫端付能量，每秒预留 10 |
| `fields.max_per_s`、`batch` | 物流口：每秒最多 20 份，每秒一批原子结算（装不下整批则整批退回） |
| `fields.unknown_address_charge` | 拨号台：未知地址不扣能量 |
| `fields.accepts_people/accepts_cargo/set_on` | 只收货开关设在被叫端：不收人员，仍收货物 |
| `fields.people_pass`、`needs_open_link` | 通过区在链路开启且被叫端接收人员时放行 |
| `fields.derivable_from_position` | 地址簿只记录见过的地址，地址不能由坐标推算 |
| `fields.both_ends_player_built`、`large_structure` | 框架是大型结构，两端都由玩家建造 |
| `fields.used_for`、`source` | 门格材料用于框架，来自外域特产 |
| `fields.decor`、`form` | 装饰方块形态：环、符文、底座、灯 |

规则见 `mw_gates::world_gate_network`，能量与批量结算沿用 `mw_gates::link`（`Rules`、`Link`）。设计文档 `docs/design/world/gate-network.md` 为提案状态。

## 待设计

- 框架 t5 的尺寸、外壳格与端口布局：没有给出。
- 门格材料由哪些外域特产合成、配比与耗时：没有给出，本分片不含 `fields.recipes`。
- 地址簿容量与复制卡牌的合成：代码里有默认容量，但说明列没有给出，未写入数据。
- 通过区的有效面积与传送落点：没有给出。
- 航段数的计算方式（距离、区域跨度）：没有给出，规则只接收调用方给的航段数。
- 门套 4 件的外观与发光：没有给出。
