# tools-expedition-pack-later 分片

喷灯、液罐读数、软管模式切换、远行背囊、铜罐、背囊软管，共 6 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `base:pack_expedition` 的 `slots`、`tanks`、`tank_capacity_ml`、`craft_grid`、`placeable_as` | 24 格物品、2 个液体罐各 8,000 毫升、内置 3×3 手工台、可放置成上锁箱子 |
| `base:canister_copper` 的 `capacity_ml`、`fluids` | 铜罐容量，只装水、燃油、冷却液 |
| `base:pack_hose` 的 `modes`、`step_ml`、`works_on`、`drink_fluid` | 三种模式（吸取、倾倒、饮用），一次 1,000 毫升，只对远行背囊起效；饮用只认清水。说明列带“（补充）”，该条标 `provisional: true` |
| `base:pack_hose_mode` 的 `switch`、`selected_tank_stored_on` | 滚轮切换模式，所选罐位记在软管上 |
| `base:pack_tank_gauge` 的 `shows`、`tanks`、`placement` | 两罐液体与毫升数、软管模式，显示在物品栏旁 |
| `base:blowtorch` 的 `fuel_from`、`fuel_fluid` | 手持燃料工具，燃料直接取自远行背囊的燃油罐 |

规则见 `mw_items::tools_expedition_pack_later`（`ExpeditionPack`、`Tank`、`Fluid`、`HoseMode`、`HoseOutcome`、`Gauge`）。

## 待设计 / 接线

- 所有条目的配方、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 喷灯的单次耗油量、耐久、伤害或烧制效果：没有给出；规则只提供 `draw_fuel(ml)`，毫升数由调用方传入。
- 软管饮用恢复多少口渴/生命：没有给出，规则只扣罐里的 1,000 毫升并回报，效果由接线方决定。
- 一个罐是否只能装一种液体：说明未写，规则按“同罐不混装，取空后可换”实现，待确认。
- 吸取时源方块或地面液体不足 1,000 毫升的处理：由调用方判断，规则只管罐。
- 倾倒到方块或地面的落点与是否放置液体方块：属世界接线，规则不含。
- 放置成上锁箱子后的锁权限、24 格物品与罐内液体在放置与拾回时的保留：没有给出，接线时需要。
- 内置 3×3 手工台复用已有手工台配方，不另写规则。
- 接线时需要：物品登记（背囊、铜罐、软管、喷灯）、液体标识登记（水、燃油、冷却液）、物品栏旁读数的界面、滚轮输入、`mw-play` 存档（`ExpeditionPack` 状态）。
