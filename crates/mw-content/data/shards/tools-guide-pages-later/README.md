# tools-guide-pages-later 分片

指南书、指南搜索、历史与书签、立体场景控件、十类指南页分类、四种嵌入组件，共 18 项。规则见 `mw_items::tools_guide_pages_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 条目类别，均为 `economy` |
| `fields.scope`、`match`、`case_sensitive`、`result` | 指南搜索：在全部页面中搜；所有关键字都要出现在标题或正文；忽略大小写；结果带摘要与所在章节 |
| `fields.back`、`history`、`bookmarks`、`bookmarks_saved` | 历史与书签：可返回上一页、有浏览历史与书签；书签随存档保存 |
| `fields.rotatable`、`layer_slider`、`annotations`、`purpose` | 立体场景：可旋转、分层滑块、标注；用于展示大型结构的搭法 |
| `fields.opens`、`reads_game_data`、`tooltip_entry` | 指南书：打开图文指南，页面直接读取游戏数据，物品提示上的“?”可进入 |
| `fields.page_class`、`open_by_default`、`unlock` | 页面分类：前五类（物品、设备、机制、敌对、区域）常开；后五类（工具、穿戴、建造、导航、队伍）首次获得对应物品时解锁 |
| `fields.machine_link_required`、`missing_link_warns_build` | 设备页：每个主线设备至少被一页关联，缺失时构建警告 |
| `fields.widget`、`reads_game_data`、`hand_written_values` | 嵌入组件：物品、配方、结构、订单示例，直接读游戏数据，不手写数值 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。均无配方。

## 规则入口

- `search(pages, query, radius)`：搜索；`History`：返回、历史、书签与存档；`Scene`、`rotate_yaw`：场景；
- `PageClass`、`GuideUnlocks`、`unlinked_machines`：分类、解锁与构建警告；
- `item_card`、`recipe_card`、`WidgetKind`：嵌入组件。

## 待设计

- 页面正文、章节划分与每类页面的具体内容：登记册未给，由调用方装配。
- 摘要窗口半径、历史最多保留页数、场景旋转步长：未给数值，由调用方传入。
- 搜索的排序与分词是实现约定（标题命中多者在前，空白分隔，全部命中），登记册只写“按关键字搜索”。
- 历史是否随存档保存：登记册只写书签随存档，实现不保存浏览轨迹。
- 分类的“对应物品”归属（哪个物品属于工具、穿戴等）：未给，由调用方判定。
- 结构组件与订单示例组件需要结构数据与订单数据，不在本包内，只登记条目，接线待做。
- 立体场景的方块布局、视角缩放与标注样式：未给。
