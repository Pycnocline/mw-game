# magic-ritual-circles-later 分片

缓转台、药草蒸馏器、法阵规划杖、晴空与伐林仪式、药草精、谐肥、三种新熬釜基料与对应药剂、十一种纯装饰方块，共 24 项，均为“提议”数值（`provisional`）。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.class` / `name` | 全部 | 登记册的类与中文名 |
| `fields.power` / `period_ms` / `range` / `recipes_are_data` / `example_recipe` | 缓转台 | 无需供电；每 10 秒转换相邻 8 格内一个方块；配方为数据，“泥土转草地”只是说明列举的例子，方块 id 未给 |
| `fields.recipes` | 药草蒸馏器 | 2 束药草加 100 毫升水，8 秒，每秒 8 能，出 1 份药草精 |
| `fields.hand_held` / `projects` / `places_blocks` / `radius_selectable` | 规划杖 | 手持，选半径后投影刻线位置与缺项，不放置方块 |
| `fields.ritual_tier` / `duration_ms` / `effect` / `scope` / `is_item` | 晴空、伐林 | 一阶晴空 10 分钟无降水只作用于范围；二阶伐林采伐成熟树木并回种树苗；仪式是配方数据而非物品 |
| `fields.replaces_herb_bundles` / `cauldron_points` / `made_by` | 药草精 | 顶替熬釜 2 束药草，只占 1 点容量 |
| `fields.made_from` / `stages_per_use` | 谐肥 | 谐粉加有机废料；施于作物一次推进 1 个生长阶段 |
| `fields.cauldron_points` / `effect` / `multiplier` / `bonus_pct` / `potion` | 熬釜基料 | 占 2 点；水息与耐热时长 ×2，负重上限 +25% |
| `fields.category` / `brewed_from` | 药剂 | 熬釜产出的效率类药剂 |
| `fields.function` / `dyeable` / `glows` / `colors` / `poses` 等 | 装饰方块 | 纯装饰无功能；可染色、发光、四色、三种姿态按说明列 |

规则见 `mw_rites::magic_ritual_circles_later`：`Transmuter`、`Distillery`、`missing_marks`、`rain_blocked`、`timber_ritual`、`add_base`、`add_extract`、`breath_ms`、`heat_stay_ms`、`carry_limit`、`fertilize`、`DECOR_LATER`。装饰方块不参与法阵判定，沿用 `magic_ritual_circles_2::counts_for_circle`（只有法阵刻线算）。

## 待设计

- 缓转台的转换配方表（输入输出方块 id）：未给，规则吃调用方传入的配方表；转换哪个相邻格（规则取第一个可转的格）与是否需要某种谐质：未给。
- 药草蒸馏器的机器配方里“所需机器 id”即自身；水的输入口、药草精输出口与供电接口：未给。
- 规划杖的法阵刻线几何：不同半径对应的刻线位置未给，规则只做“所需位置减已放位置”的缺项计算，位置表由法阵规则提供。
- 晴空仪式的范围半径与耗材、伐林仪式的范围、原木数量和回种树苗的种类：未给；两个仪式的阶数沿用说明列，其余启动规则与已有仪式相同的部分不重复。
- 药草精“顶替 2 束药草”在熬釜点数里的换算：熬釜里药草束本身占点数未给，规则只给药草精占 1 点。
- 三种基料与已有五种基料共用同一熬釜，但已有 `Base` 枚举不含它们（本任务不改已有文件），新基料的占点、药效函数在本模块；接线时需把新基料并入熬釜选择。
- 三种药剂的持续时间、瓶数与配方：说明列只说“效率类药剂”，未给，没有编造。
- 浅晶系、古旧系方块的材质、硬度、配方，谐晶方块四色与谐像三种姿态的具体名称：未给。
- 十一种装饰方块的 `class` 在登记册中为 block/decor；染色方式（染料或染色缸）未给。
- 接线时需要：方块与物品登记、相邻方块读取与转换、供电、降水与树木的世界查询、熬釜界面加入新基料、药效在呼吸、高温区、负重计算处的接入。
