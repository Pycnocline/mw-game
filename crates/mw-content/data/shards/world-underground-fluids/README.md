# world-underground-fluids 分片

组号 `world-underground-fluids`，18 个 id，机制在 `crates/mw-fluidfield/src/world_underground_fluids.rs`（单周期产量与储量沿用已有 `field.rs`、`ledger.rs`），测试在 `crates/mw-fluidfield/tests/world_underground_fluids.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:pump_manual` | `tier` 1；地表浅田的手动抽取，满足第一批化工配方 |
| `base:pump_t2`..`_t6` | `tier` 2–6；`cycle_ms` 10000；`settle_order` 多台按编号升序结算 |
| `base:pump_pad` | `tier` 2；抽取机与田之间的接口件，保证每田设备编号稳定 |
| `base:field_gauge` | `tier` 1；显示当前产率、储量比例与降到维持产量的预计周期 |
| `base:hab_gas_separator_t3`..`_t5` | `tier` 3–5；就地从当地流体产出气源 |
| `base:fluid_crude`、`gas`、`brine` | `tier` 1；`field_fluid` 为田内流体名 |
| `base:fluid_geothermal` | `tier` 2；地热田出产 |
| `base:fluid_noble_near`、`far`、`deep` | `tier` 1；`region` 近、远、深外域；经运输送回本土 |

无条目标 `provisional`：说明列没有“暂定/提议”字样。

## 实现约定

- 设备编号从 1 起按田发放，拆除后不回收、不重排（说明列只要求“稳定”）。
- 读数仪的储量比例以千分数给出，预计周期为产量降到维持产量所需周期数。

## 待设计（说明列未给出，不编造）

- 各档电动抽取机的产量差异（说明列只给统一的 10 秒周期，实现按田数据产量，不按档位缩放）。
- 手动泵的单次抽取量与冷却；底座与抽取机的尺寸和摆放规则。
- 气体分离器各档的产出流体、速率与耗能。
- 流体的物理属性（密度、温度、粘度）与配方，见 `docs/design/world/fluid-physics.md`。
- 外域特有流体的运输方式与速率。
