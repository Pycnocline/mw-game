# power-fission-core-later 分片

裂变堆芯后期内容 17 项：衰变热电池与衰变芯块、新燃料棒、燃料棒接口与夹钳、乏燃料储运桶，以及热均衡块、冷却剂缓存块、堆壳加固板、堆芯蒸汽口与信号口，池式大堆芯的控制器与燃料格架，乏燃料水池控制器与冷却燃料棒，干式贮存场控制器与陈化燃料棒。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`machine`、`structure`、`supply`、`tool`、`decor` |
| `fields.output_cap_units_per_s` | 衰变热电池输出上限（单位/秒） |
| `fields.output_rule` / `fields.rule` | 强度每满一个半衰期减半并向下取整，不连续衰减（规则沿用放射源） |
| `fields.coefficient` | 强度到输出的系数，待定，填 `null` |
| `fields.full_power_seconds` / `fields.becomes` | 新燃料棒满功率可用秒数及耗尽后的物品 |
| `fields.max_heat_per_s` / `fields.loss` | 热均衡块每秒最多搬热及耗损 |
| `fields.absorb_heat_once` | 冷却剂缓存块一次性吸热上限 |
| `fields.shell_capacity_bonus_heat` | 堆壳加固板增加的堆壳容量（热） |
| `fields.heat_to_steam_ratio` | 蒸汽口换算比，待定，填 `null` |
| `fields.inputs` / `fields.outputs` / `fields.connects` | 信号口收发的信号与可接的开关 |
| `fields.logistics_access` / `fields.holds` | 接口与储运桶可被物流存取的内容 |

规则见 `mw_reactor::power_fission_core_later`。`provisional` 条目：`decay_generator_t1`（系数待定）、`fission_steam_port_t3`（1 热换 2 毫升蒸汽，暂定）。

## 待设计

- 衰变热电池：强度到输出的系数未给出，规则里以参数传入；失效阈值也未给出。
- 蒸汽口：热到蒸汽的换算比未给出；蒸汽如何交给汽轮机或蒸汽机属流体接线。
- 乏燃料储运桶容量、放射防护范围未给出，`RodStore` 以 `capacity` 参数表示。
- 信号口输出的信号编码（温度与状态用哪种信号线制式）属逻辑与控制篇。
- 配方：分片里没有 `fields.recipes`。燃料循环的四条暂定配方在 `src/shard_items/fuel_recipes.rs`，水池说明见 `docs/design/power/pool-core.md`。
- `base:fission_rod_spent`、`base:decay_pellet_spent` 由其他分组登记。

## 接线时需要的东西

- 方块、物品登记与贴图模型，蓝图里堆壳格与口的位置。
- 热均衡块、冷却剂缓存块、加固板要接进 `mw_reactor::fission::Core` 的格子类型（本组没有改 `Cell` 枚举），逐毫秒推进需由接线方调用 `equalize`、`CoolantCell::absorb`、`shell_capacity`。
- 燃料棒接口与储运桶需要物流接口与存档编码（本模块的 `RodStore` 尚无存档格式）。
- 信号口需要 `threshold_switch` 的信号线接线；蒸汽口需要蒸汽输出口。
- 衰变热电池需要电网输出口与芯块槽，以及芯块放入时间的存档。
