# tools-modular-tools-3 分片

握柄、箍件、纸样、铸模、五种基础工具、野外修补包、刻模台、熔炼池、浇铸台、修复台与三类改装件，共 17 条 52 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `gear` |
| `fields.material` / `fields.durability_coef_pct` | 握柄材料与耐久系数（百分比），取自 `crates/mw-gear/data/materials.json`；燧石不可做握柄，故握柄只有 8 项 |
| `fields.durability_bonus` | 箍件的固定耐久加值，同取自材料表；9 种材料都可做箍件 |
| `fields.part` / `fields.method` / `fields.materials` | 纸样与铸模对应的部件（形状名、`handle`、`binding`）；纸样用刻模台手工成形（木、燧石、骨） |
| `fields.pressed_from` / `fields.reusable` / `fields.required_for` | 铸模首次用同形状木部件压出，之后反复使用，金属部件浇铸必需 |
| `fields.shape` / `fields.tier_range` / `fields.role` | 工具形状、档位范围 t0 至 t5、用途；锤兼作框架方块朝向切换 |
| `fields.restore_pct` / `fields.daily_limit_per_tool` / `fields.replaces_repair_bench` | 修补包恢复最大耐久的百分比、每把工具每游戏日次数、不替代修复台 |
| `fields.adds_yield` / `fields.metering` / `fields.micro_per_part_unit` | 熔炼池只熔化不加产量，每种液体单独按微份计量，1 份 120 微份（与 `mw_gear::UNITS_PER_PART_UNIT` 一致） |
| `fields.needs_mold` / `fields.deduct` / `fields.partial_cast` | 浇铸台需要铸模、整份扣除、不足一个部件不开浇 |
| `fields.dismantle_refund_pct` / `fields.batch_repair` | 修复台拆下改装件返还一半材料，可批量修复 |
| `fields.efficiency_pct` / `fields.durability_pct` / `fields.stack` | 加速、加固改装件的加成，同类取上限 |
| `fields.only_shape` / `fields.max_blocks` / `fields.wear_per_block` / `fields.chain_to_other_trees` | 伐木改装件仅斧、最多 64 块、每块耗 1 点耐久、不连锁到别的树 |

规则见 `mw_gear::tools_modular_tools_3`。`tier` 对工具类条目填 0（起始档位），完整范围在 `tier_range`。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 全部配方（输入、耗时、机器）：Issue 没有给出任何用量，不编造，所以没有 `fields.recipes`。刃部、握柄、箍件的材料份数沿用 `mw_gear::Part::units`。
- 改装件槽位数量与安装、拆卸的材料成本：未给。修复台返还“一半”按向下取整。
- 效率与耐久加成按整数向下取整（如木刃效率 2 加 10% 仍为 2）；是否改为向上取整待定。
- 伐木改装件的“相连”邻域：当前按 26 邻域（含斜向）计，同一棵树由调用方的判定函数区分；树叶、藤蔓是否算原木未给。
- 野外修补包使用时工具已损坏是否允许：当前允许，同样恢复 25%。
- 游戏日长度：规则只接收调用方给的游戏日编号。
- 工具伤害、速度、五种工具的硬度范围之外的数值（刀“伤害低、速度快”）：未给。
