# tools-inventory-sorting-later 分片

整理方案、批量移动键、压缩与解压、合成格旋转、拖拽均分、滚轮移动，共 6 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `base:ui_sort_profiles`：`rules_saved`、`chosen_by`、`per_container_override` | 保存多套排序规则，按容器类型自动选用，单个容器可覆盖 |
| `base:ui_move_hotkeys`：`actions`、`rebindable` | 同类全部、全部、一个、丢出四种动作，热键可自定义 |
| `base:ui_compress_item`：`ratio`、`compress_from`、`compress_to`、`reverse`、`lossless` | 9 个同类锭压成块，反向解开按配方的逆过程，不丢失 |
| `base:ui_grid_rotate`：`rotates`、`for` | 旋转合成格内的摆放，便于对称配方 |
| `base:ui_drag_distribute`：`right_drag`、`left_drag` | 右键拖过多格均分，左键拖过同类合并拾取 |
| `base:ui_wheel_move`：`wheel`、`target` | 悬停物品滚动滚轮，一个一个移到另一边 |

规则见 `mw_items::tools_inventory_sorting_later`：`SortProfiles`、`SortRule`、`sort_with`、`MoveHotkeys`、`MoveMode`、`bulk_move`、`Compressible`、`find_compressible`、`compress`、`decompress`、`rotate_grid`、`drag_split`、`drag_collect`、`wheel_move`。

## 待设计 / 接线

- 所有条目都是数据条目，没有给出配方、耗时与机器，本分片不含 `fields.recipes`。
- 整理方案：除“按类别”外有哪些规则、容器类型清单、方案数量上限：没有给出。规则里的 `Name`、`CountDesc` 是接线用的最小集合，待确认。
- 批量移动键：默认键位、丢出的数量与落点、与锁定格的交互（规则中已锁格一律不动）：没有给出，`MoveHotkeys` 默认为空表。
- 压缩与解压：除锭与块以外是否还有别的压缩对，没有给出；规则按配方自动识别“n 个同种合成 1 个”的配方（n 取自配方，锭块为 9）。背包放不下时整份保持原样。
- 合成格旋转：只处理方格（2×2、3×3）；旋转方向、按键、是否连带镜像：没有给出。
- 拖拽均分与合并拾取：合并拾取的上限取堆叠上限；与已有同类拖放规则（`transfer::drag`）的按键映射，由接线方决定。
- 滚轮移动：滚动方向与移动方向的对应、“另一边”如何选定：没有给出，规则以刻度正负区分。
- 接线时需要：界面、热键设置页、存档里的 `SortProfiles` 与 `MoveHotkeys`（均提供 `to_json` 或 serde）、客户端滚轮事件。
