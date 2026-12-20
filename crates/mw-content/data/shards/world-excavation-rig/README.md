# world-excavation-rig 分片

组号 `world-excavation-rig`，24 个 id，机制在 `crates/mw-oredist/src/world_excavation_rig.rs`（逐层计时沿用已有 `rig.rs`），测试在 `crates/mw-oredist/tests/world_excavation_rig.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:rig_t2`、`_t4`、`_t6` | `tier` 2/4/6；`radius` 4/8/16（正方形覆盖，边长 2r+1）；`block_ms` 1000/500/250；`order` 逐层向下；`targets` 只采矿体 |
| `base:rig_frame` | `extends_coverage`：可扩展覆盖（扩展规则待设计） |
| `base:rig_backfill_head` | 采走后在原位放填料；缺料位置进待回填清单，补料后按记录顺序补放 |
| `base:rig_drillfluid_port` | 接钻液，每 20 块 1 份 |
| `base:rig_output_port` | 原矿块交给选矿链，`multiplies` false |
| `base:rig_controller` | 记录当前层、阶段与每层原始矿体位置；采完提示“矿体已清空” |
| `base:item_ore_chunk_<矿>` | 11 种；`micro` 330：每块当量 330 微份 |
| `base:item_stone_powder` | 破碎机副产物 |
| `base:item_backfill` | `recipes`：1 份石粉压成 1 块回填料 |
| `base:item_drillfluid` | 每 20 块 1 份，按块累计 |
| `base:mat_backfill_binder`、`base:vehicle_dolly` | 登记册标“补”的条目，仅有用途说明 |

无条目标 `provisional`：说明列没有“暂定/提议”字样。

## 待设计（说明列未给出，不编造）

- 压制回填料的机器 id 与耗时（配方里为 `null`）。
- 框架扩展覆盖的方式与上限。
- 钻液“微份”与整份的换算比例（已有 `rig.rs` 按每块 6 微份、120 微份一份计，本组只按“每 20 块 1 份”记账）。
- 缺钻液时平台是否停工。
- 回填胶结料对填料强度的具体影响；手推平板车的载量与速度。
- 原矿块当量的单位含义（“份”）与选矿链的接收规则。
