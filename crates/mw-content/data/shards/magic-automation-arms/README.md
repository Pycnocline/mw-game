# magic-automation-arms 分片

高密度谐罐、注谐机械臂 1 到 3 级、布局预设卡、注谐样板，共 6 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类：`machine`、`component` |
| `fields.capacity`、`output_per_s`、`reserve_only` | 谐罐容量（谐）、出料上限（谐每秒）、仅作储备 |
| `fields.place_ms`、`power_per_s` | 机械臂每放一件的毫秒数；工作功率（能每秒） |
| `fields.pedestal_limit` | 底座数上限；`null` 表示说明列没给 |
| `fields.layout_card`、`network_supply` | 是否支持布局预设卡；是否接存储网络供料 |
| `fields.tiers` | 布局预设卡可用档位范围 |
| `fields.records`、`guarantees`、`enables` | 卡或样板记录的内容与作用 |

规则见 `mw_magic::magic_automation_arms`。

## 暂定

`base:infusion_pattern`（说明列标“提议”）标 `provisional: true`。

## 待设计

- 1 级机械臂的底座数上限：说明列只给 2 级的 8 副，1 级没给，数据为 `null`，规则不额外限制。
- 3 级“接存储网络供料”的接口与下单流程：说明列只有一句话，规则只提供样板对库存的缺口计算。
- 各设备的合成配方：Issue 没有给出材料与数量，没有编造，因此没有 `recipes`。
- 布局预设卡的各档差异：说明列写 t1-t3，没有区分，数据不区分。
