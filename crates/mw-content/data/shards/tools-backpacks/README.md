# tools-backpacks 分片

三档背囊、其材料与捡拾过滤，共 8 项。规则见 `mw_items::tools_backpacks`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`wear` |
| `fields.grade` | 数据条目的档位：`G3` |
| `fields.max_kinds` | 捡拾过滤最多种类数，9 |
| `fields.slots` | 背囊额外格数：布袋 9、皮背包 18、加固背包 36 |
| `fields.role` | 材料作用：`material`、`clasp` |
| `fields.recipes` | `inputs`（物品标识，数量未给）、`outputs`（`[标识, 件数]`）、`machine`（未给，为 null） |
| `fields.source`、`needs_creature_drop` | 合成布由工厂产出，不依赖生物掉落 |
| `fields.used_by` | 该材料用于哪些产物 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。

## 待设计

- 各配方输入的数量、耗时、机器：登记册只写“布与绳”“皮革与铜扣”“钢扣与合成布”，没有数量，数据里只列输入种类，`machine` 为 null。产出数量按 1 件记。
- 皮革配方只取“由生皮鞣制”，生皮标识取自登记册 `base:hide`，鞣制数量、耗时、机器未给。
- 合成布、铜扣、钢扣的制作配方：登记册未给，没有编造。
- 捡拾过滤的含义（只捡表内还是不捡表内）：登记册未写，规则提供 `FilterMode::{Only, Except}` 两种，默认由接线侧选择；空表放行一切。
- 背囊的物品栏位（背部槽）沿用 `Expand::Pack`，不能放进别的包；背囊的堆叠上限、耐久未给。
