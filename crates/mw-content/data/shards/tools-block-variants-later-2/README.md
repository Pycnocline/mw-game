# tools-block-variants-later-2 分片

8 色染色属性、涂色刷、荧光刷、两种新建材与 31 条外观，共 43 项。规则见 `mw_items::tools_block_variants_later_2`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | `look`（外观）、`tint`（染色属性）、`wear`（荧光刷） |
| `fields.family`、`base` | 外观所属族与它的底方块：瓷砖、金属块、大理石、沙、泥土、石头、混凝土、玻璃、木板 |
| `fields.look_only`、`orthogonal_to` | 外观只改样子，与染色、发光互不影响 |
| `fields.color` | 染色属性的颜色：白黑红橙黄绿蓝紫 |
| `fields.targets`、`kept_on_drop` | 可染色的方块类别；挖下后染色保留在物品附加数据 `block.tint` |
| `fields.paint_per_block`、`repeat_same_kind` | 涂色刷每方块耗 1 点涂料，可连续刷同种方块 |
| `fields.glow_level`、`adds_color`、`removed_by` | 荧光刷亮度 6，不带颜色，用 `base:scraper` 去掉 |
| `fields.drops_base_block` | 金属块、大理石挖下后回到基础块 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。

## 待设计

- 涂色刷的涂料容量、涂料来源与补充方式：登记册只写“每次耗 1 点涂料”，规则里涂料池由接线侧给数。
- 对已是同色的方块再刷是否耗涂料：未给，规则按照常耗 1 点。
- 荧光刷的耐久与每次耗损、刮刀去发光的耗损：未给。
- 发光是否随挖下保留：只写了染色保留，规则里发光不保留。
- 金属块与大理石的配方：只写“由石材类加工产出”，没有输入、耗时与机器，不编造。
- 涂色刷、荧光刷的配方：未给。
- 地毯的基础标识：登记册只有 `base:carpet_{color8}`，规则按前缀 `base:carpet` 判定可染色。
- 外观的挖下与切换方式（凿子等）由另一组 `tools-block-variants-later-1` 定义，本组只给清单。
