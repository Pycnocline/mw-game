# endgame-cls-preset-later 分片

恒星熔炉的 8 个外观预设：默认、七彩、余烬、蔚蓝、翠绿、紫晕、灰烬、暮光。阶段为首版之后（later）。规则见 `mw_endgame::endgame_cls_preset_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 无档位，不写 |
| `provisional` | 全部为 false：说明列没有“暂定”“提议” |
| `fields.class` / `target` | `preset`，作用对象为恒星熔炉外观 |
| `fields.palette` / `palette_note` | 颜色的英文标签与说明列原话（白金色、暗红偏橙、蓝白色、青绿色、紫色光晕、单色灰、橙紫渐变；七彩为随批次进度循环） |
| `fields.unlock` | 解锁条件：`event` 与可选的 `value`；默认为 `null`，出厂可用 |
| `fields.cosmetic_only` / `costs_fuel` / `affects_numbers` | 纯外观，不耗燃料，不影响任何数值（出自恒星外观台的说明） |

解锁事件：`first_smelt_batch_done`（熔炼舱首批完成）、`first_ignite`（首次点火）、`burn_level_reached`（燃烧档到过 3）、`first_plasma_stream`（等离子舱首次出流）、`star_points_total`（累计得到 10 点星痕）、`shutdown_count`（熄火 1 次）、`rings_built`（三环全部建成）。

## 待设计

- 具体色值、光晕大小、自转快慢：说明列只写颜色名，未给色值，数据里只记标签与说明列原话。
- “七彩”的循环周期与色相表：未给。
- “熄火一次”的定义：代码按“核心由点着变为熄着”计数（燃料耗尽或手动熄火都算）；现有核心只有燃料耗尽才会熄火，手动熄火接口尚无。
- “首批高温冶炼完成”按熔炼舱订单有完成批次计；熔融舱的批次不算。
- “三环全部建成”的环数由结构层告知（`set_rings_built`），本包不读结构。
- 外观台（`base:star_forge_cosmetic_console`）本身不在本组。

## 接线时需要的东西

- 数据条目 kind 为 `data`，不是物品，不需要物品或方块登记；外观台读取已解锁列表。
- 每个模拟帧后调用 `Tracker::observe_core`、`observe_forge`；新订单替换旧订单前必须先观察一次。
- 建成环数变化时调用 `set_rings_built`；`Tracker::save/load` 随熔炉存档。
- 外观台选择走 `Console::select(look, &tracker)`，未解锁返回 `Locked`。
