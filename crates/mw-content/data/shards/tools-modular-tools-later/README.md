# tools-modular-tools-later 分片

模块化工具后期内容 27 项：鹤嘴锄与重劈刀两件工具、两种形状各 9 种材料的刃部（18 个）、两张纸样、两个铸模、工具碎片、样板箱，以及工具属性提示数据条目。规则见 `mw_gear::tools_modular_tools_later`（`mod.rs` 放形状、可挖类别、近战位、铸模，`bench.rs` 放碎片、样板箱、提示）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；刃部取材料档位（木 0、燧石与骨 1、青铜与铁 2、钢与镍钢 3、钛 4、钨 5），属性提示不定档 |
| `fields.class` | 登记册类别：`gear` |
| `fields.shape` | 形状键名：`mattock`、`cleaver` |
| `fields.material` / `fields.material_units` | 刃部材料与用量：2 份，规则同其他刃部 |
| `fields.can_dig` / `fields.cannot_dig` | 鹤嘴锄可挖的方块类别与不能挖的类别（岩石，与硬度等级无关） |
| `fields.parts` | 工具由刃部、握柄、箍件三部件组成 |
| `fields.melee_slot` | 重劈刀与剑、矛同占近战位 |
| `fields.damage` / `fields.attack_interval_ms` | 重劈刀伤害与出手间隔：说明只写“出手慢、单次伤害高”，数值未给，填 `null` |
| `fields.used_at` / `fields.first_press_from` | 纸样用于刻模台，铸模用于浇铸台；铸模首次用同形状木部件压出，规则同已有铸模 |
| `fields.per_dismantle` / `fields.shards_per_unit` / `fields.smelt_at` / `fields.dismantle_forced` | 碎片：拆解一个已损坏部件得 1 个，同材质 4 个在熔炼池得 1 份，不强制拆解 |
| `fields.accepts` / `fields.paged_by` / `fields.shows` / `fields.networked_storage_supply` | 样板箱：只接纸样与铸模，按部件分页，显示已有与缺失，接联网存储时供刻模台与浇铸台取用 |
| `fields.trigger` / `fields.per_part` / `fields.pattern_mold_shows` | 属性提示：按住功能键，逐部件显示材质、耐久、特性、可修复材料、对各类敌人的加成；纸样与铸模显示可用材料 |
| `fields.repair_material` / `fields.enemy_bonus` | 提示里这两项的内容未给，填 `null` |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。无配方：Issue 没给配方、耗时与机器。

## 待设计

- 重劈刀的伤害、出手间隔、与特性的配合：未给。
- 鹤嘴锄的“木类方块”具体包含哪些方块、挖掘效率相对其他形状的系数：未给，规则里只有五个类别（土、沙、砾、木类、岩石）。
- 工具碎片：木、燧石、骨不经熔炼成形，它们的碎片能否在熔炼池熔化未给，规则里不限制；碎片是否区分部件种类未给，按材质计数。
- 样板箱：容量、页面排布、联网存储接口未给；规则里只做“只收纸样与铸模、按页名取放、对照清单列缺失”。
- 属性提示：可修复材料、对各类敌人的加成内容未给；纸样与铸模显示的“可用材料”清单未给。规则里的 `tooltip` 只返回逐部件材质与特性和整件耐久。
- 新形状不进已有的 `Shape` 枚举（那属于已有文件），所以用 `LaterShape`、`LaterTool` 单独表达，性能公式相同；接线方如要统一，需要在已有枚举里加两个变体。
- 纸样、铸模、刃部、工具的配方与耗时：未给。

## 接线时需要的东西

- 物品与方块登记（含样板箱）、贴图模型、样板箱界面、属性提示界面。
- 修复台“拆解”交互调用 `ShardBag::dismantle`；熔炼池调用 `ShardBag::smelt`。
- 近战位装备逻辑调用 `MeleeSlot::equip`；挖掘判定调用 `mattock_can_dig`。
