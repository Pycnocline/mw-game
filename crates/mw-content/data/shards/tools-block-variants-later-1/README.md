# tools-block-variants-later-1 分片

雕刻刀、三种新增基础建材（混凝土、砖、瓷砖）和 7 个外观族的外观属性值，共 43 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `base:chisel` 的 `scroll_switches_look`、`right_click_changes_placed_block`、`consumes_material`、`consumes_durability` | 滚轮切换外观，右键已放置方块改变外观，不耗材料与耐久 |
| 基础建材的 `tier`、`look_base`、`look_family` | 混凝土 t1（无色基础建材）、砖 t0（黏土砖块）、瓷砖 t1（窑内烧制，室内洁净风格），都是外观系统的底 |
| 外观条目 `fields.family`、`index`、`family_count` | 所属外观族、族内序号（即滚轮顺序）、族内种数：石头 8、木板 6、玄武岩 6、玻璃 4、原木 4、混凝土 6、砖 5 |

规则见 `mw_items::tools_block_variants_later_1`（`LookFamily`、`BlockLook`、`Chisel`、`BASE_BLOCKS`）。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`（瓷砖仅知道在窑内烧制）。
- 外观族与基础建材的对应：登记册只说混凝土、砖、瓷砖是“外观系统的一个底”。石头、木板、玄武岩、玻璃、原木各族对应哪些底方块没有给出；规则只按族处理，由接线方决定哪个方块属于哪个族。瓷砖外观属于下一组（tools-block-variants-later-2），本组不含。
- 雕刻刀的滚轮顺序取登记册列出的顺序；序号超出瞄准方块所属族时，规则取该族末尾，界面如何提示待定。
- 外观在存档里的存放方式（方块状态位数）、联机同步、贴图与模型：属接线与客户端，规则只提供族与序号。
- 雕刻刀物品与四个方块、43 个外观值的登记、中文名：由主线程统一做。
