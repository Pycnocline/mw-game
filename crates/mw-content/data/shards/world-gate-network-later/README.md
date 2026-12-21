# world-gate-network-later 分片

跃迁门网络后期内容 7 项：门核心晶体、拨号晶体、地址卡、门信号口、门底座伪装件、首次跃迁通行奖杯、门禁面板。kind 分布：item 4、block 2、trigger 1。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.required_by`、`missing_effect` | 核心晶体是门框架必需件，缺失时框架只显示轮廓 |
| `fields.book_slots`、`upgrade` | 拨号晶体决定地址簿条数，建议 12 条（**暂定**，`provisional: true`），升级只增加条数 |
| `fields.records`、`copyable`、`hand_over_writes_book` | 地址卡记录一个门地址，可复制，交给他人即可写入其地址簿 |
| `fields.multiplayer_allowed` | 多人游戏是否允许使用：设计篇待确认，记为 `pending` |
| `fields.signals`、`can_dial`、`can_change_rules` | 信号口只输出开启、来电、关闭三种信号，不能拨号或改规则 |
| `fields.set_on`、`allows`、`rejected_charge` | 门禁面板设在被叫端，名单外拨号被拒，主叫端不扣能量 |

规则见 `mw_gates::world_gate_network_later`，链路沿用 `mw_gates::link`，地址簿与复制成本沿用 `mw_gates::address`。

## 待设计

- 核心晶体由门格材料与哪些外域特产合成、配比与耗时：没有给出，本分片不含 `fields.recipes`。
- 拨号晶体的升级档数与每档增加的条数：只说“升级只增加条数”，没有数值。
- 地址卡在多人游戏中是否允许使用：设计篇待确认。
- 门禁面板名单容量、未装面板时的默认策略：没有给出，规则里假定未装面板不设限、装好后空名单拒绝全部。
- 信号口的输出强度、脉冲宽度与朝向：没有给出。
- 底座伪装件可替换的建材范围：只写“任意本类建材”，具体清单没有给出。
