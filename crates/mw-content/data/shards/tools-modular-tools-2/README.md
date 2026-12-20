# tools-modular-tools-2 分片

7 种形状（镐、斧、锹、锤、刀、剑、矛）× 9 种材料的刃部，共 63 项。规则见 `mw_gear::tools_modular_tools_2`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 材料的工艺档位（t0 至 t5） |
| `fields.class` | 登记册类别：`gear` |
| `fields.shape` | 形状键名：`pickaxe`、`axe`、`shovel`、`hammer`、`knife`、`sword`、`spear` |
| `fields.material` | 材料键名：`wood`、`flint`、`bone`、`bronze`、`iron`、`steel`、`nickel_steel`、`titanium`、`tungsten` |
| `fields.hardness` | 硬度等级，取自对应材料声明 |
| `fields.efficiency`、`durability` | 效率、基础耐久；材料声明没给数值的不写 |
| `fields.traits` | 特性键名，无特性为空表 |
| `fields.recipes` | 浇铸：`inputs` 为 2 份材料（`Part::Blade` 的用量），`outputs` 为 1 个刃部，`machine` 未给为 null |

刃部的数值只取决于材料，与形状无关。没有 `provisional` 条目：登记册没有写“暂定”或“提议”。

## 待设计

- 只有木、燧石、青铜、钢的材料声明给出了效率与基础耐久，其余材料（骨、铁、镍钢、钛、钨）只给了硬度、特性或定性描述，数据里不写效率和耐久。现有材料表 `crates/mw-gear/data/materials.json` 里有这些数值，来源不是登记册，需要确认。
- 配方机器、耗时：未给；骨、木、燧石是否走浇铸（登记册称骨为手工成形）：未给，配方统一按“2 份材料”列出，需要设计确认。
- 各形状的差异（攻击、挖掘方块类型、耐久消耗）：未给，刃部数值只取决于材料。
- 铁、镍钢、钛、钨在登记册里的阶段为后续，但本组展开的 63 项含它们，数据按分片计划全部列出。
