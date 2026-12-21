# magic-fiber-weaving-equipment 分片

缝纫台、谐质富集台、染色缸，工装外套、手套、帽各三级，以及八种矿晶，共 20 项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.cloth_per_jacket` | 缝纫台 | 8 匹布得 1 件工装外套 |
| `fields.ore` / `rigid` / `out_cluster` | 富集台 | 每簇 1 块矿石加刚 4 得 1 簇矿晶 |
| `fields.consumes` / `essence` | 染色缸 | 只耗染料与水，谐质耗用 0（提议） |
| `fields.slot` / `module_slots` | 工装 | 部位与模块位数（2 个） |
| `fields.crush_powder` | 矿晶 | 粉碎得 3 份矿粉 |
| `fields.recipes` | 工装、矿晶 | `inputs`、`outputs`、`machine`；布料与矿石用占位键 `cloth`、`ore:<种类>` |

规则见 `mw_gear::magic_fiber_weaving_equipment`：`sew` 布匹不足不扣料，`enrich` 整批做或整批不做，`crush` 每簇 3 份矿粉，`Gear::install` 限 2 个模块位。手套与帽的一级用布 4、二级三级工装条目标 `provisional`。

## 待设计

- 工装手套与帽二、三级的用布数：说明列只写“按能级配比（提议）”“同上（提议）”，没有数值，没有编造，也没有配方。
- 工装外套二、三级的用布数：说明列只给缝纫台“8 匹布得 1 件”，按 8 记，条目标 `provisional`，需评审确认是否随档位变化。
- 布与矿石的登记 id、矿粉与染料、水的 id：不在本分组，配方里用占位键。
- 缝纫、富集、粉碎、染色的耗时与耗能：未给。
- 工装与改装模块提供的具体属性、模块清单：未给。
- 染色缸的染料种类、染料与水的用量：未给。
