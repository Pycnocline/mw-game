# bio-cls-tool-later 分片

六件手持农业工具：蜂巢定位器、土壤探针、嫁接刀、洒水壶、取巢勺、手提篮，共 6 项。规则见 `mw_crops::bio_cls_tool_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 均为 `tool` |
| `fields.hand_held` | 手持，均为 `true` |
| `fields.range`、`filter`、`none_message` | 定位器搜索半径（格）、过滤方式（只能选已鉴定过的蜂种）、找不到时的提示 |
| `fields.targets`、`shows` | 探针可点选的目标与显示项 |
| `fields.pollinated`、`unpollinated` | 嫁接刀对被授粉与未授粉树叶的掉落与概率（万分点） |
| `fields.area`、`moist_ms` | 洒水壶浇灌范围与按湿润计的时长（毫秒，游戏时间） |
| `fields.yield`、`hive_kept`、`regen_ms` | 取巢勺每次所得、蜂巢是否保留、再采等待（毫秒） |
| `fields.slots`、`accepts`、`auto_pickup` | 手提篮格数、可装类别、采摘时自动入篮 |

`provisional: true` 的条目：`base:tool_hive_locator`、`base:tool_grafter`、`base:tool_basket`（说明列写“提议”）。探针、洒水壶、取巢勺无“暂定/提议”字样，不标。

## 待设计

- 定位器的距离口径：说明列只写“128 格内”；规则按三维欧氏距离、含 128 格，距离相等取序号小者。
- 定位器的指示方式（箭头、方位或提示）：未给，规则只返回序号与距离平方。
- 探针“基质”与“光照”的读数格式、光照等级范围：未给，规则原样传入。
- 嫁接刀对未授粉树叶是否保留树叶：说明列未写，规则返回空。
- 洒水壶的装水量、每次装水可浇灌的次数：未给，规则不限；浇灌 3×3 按点选方块所在层的水平范围。
- 取巢勺每次得到的雄蜂数（“若干只”）：未给，由调用方传入。
- 手提篮每格堆叠上限：未给，由调用方传入；种子、食材、饲料的类别判定由接线层按物品登记提供。
- 各工具的合成配方与耐久：未给，不含 `recipes`。
