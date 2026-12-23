# 数据装配指南

[决策 0007](../decisions/0007-platform-and-dlc.md)把内容选择交给宿主。宿主可以只用空目录，也可以装配基础沙盒或当前的完整试玩。选定一套内容后，背包、配方查询、工场和电网应使用同一张表或同一装配顺序。

## 三个入口

| 用途 | 创建物品与配方表 | 物品 | 配方 |
| --- | --- | ---: | ---: |
| 空内核 | `mw_items::Catalog::default().build()?` | 0 | 0 |
| 基础沙盒 | `mw_sandbox::builtin()?` | 87 | 23 |
| 现有试玩 | `mw_content::default_items()?`，桌面可用 `mw_play::default_items()?` | 1931（桌面再加玩法包） | 770（同） |

`mw-items` 只提供类型、校验、背包和合成能力，没有内容表。`mw-world` 的新注册表保留编号 0 的空气。`mw-worldgen` 的常规地形调色板不安装外部稀有矿种。当前桌面仍选择完整试玩，客户端的玩法开关和界面拆分由 #954 另行跟进。

## 自选物品与配方

例如，在基础沙盒上只接入工厂。

```rust
let mut catalog = mw_items::Catalog::default();
mw_sandbox::append_items(&mut catalog)?;
mw_machine::append_items(&mut catalog)?;
let (items, recipes) = catalog.build()?;
```

完整试玩按以下顺序装配。每个入口都接受 `&mut mw_items::Catalog`，返回 `Result<(), mw_items::DataError>`。

| 顺序 | 调用 | 数据位置 | 增加物品 / 配方 |
| --- | --- | --- | ---: |
| 1 | `mw_sandbox::append_items` | [基础沙盒](../../crates/mw-sandbox/data/themes/)，按主题分文件 | 由主题文件决定 |
| 2 | `mw_content::append_region_items` | [遗迹与外域](../../crates/mw-content/data/region_items.json) | 41 / 0 |
| 3 | `mw_machine::append_items` | [工厂](../../crates/mw-machine/data/) | 66 / 77 |
| 4 | `mw_vault::append_items` | [库网](../../crates/mw-vault/data/) | 160 / 161 |
| 5 | `mw_content::shard_items::append_shard_items` | [工业类分片](../../crates/mw-content/data/shards/)：industry、power、logistics、world 的 `item` 条目 | 732 / 506 |

第 5 步在 `mw_content::default_items` 和桌面 `mw-play` 的装配中都在玩法包物品之后装入，桌面在其他方块登记后再调用 `register_shell_blocks`。分片里的 `material` 暂不接入。`industry-`、`power-` 分组的 233 个 `block` 条目（不含带 `placement` 的露头）由 `mw_content::shard_blocks::register_shell_blocks` 登记为占位外观的机器壳方块，接在现有全部方块之后，并追加同名放置物品；调用方在登记完其他方块后调用。五种一档工位（压碎机、压板机、成型机、车床、拉丝机）的机器配方按[暂定平衡表](../../crates/mw-content/src/shard_items/balance.rs)补能耗与工时，编号前缀 `shardm_`，待平衡；其余工位的配方跳过。225 个机器壳放置物品各补一条暂定合成配方（编号前缀 `shardm_shell_`，待平衡、待设计）：有行为映射且有上一档同类机器的 40 台走工作台升级（中心放上一档机器，外圈放本档电缆与铁板、齿轮、电路板，零件表见 `UPGRADE_PARTS`），其余 185 个（加洁净车间的 6 个壳共 191 个）走装配机配方，材料与工时按档位递增（`assembled_cost`）。`industry-circuits`（洁净车间）分组已接入，排在分组表最后，使前面的物品与方块编号不变（13 个物品、6 个机器壳）。机器壳的行为映射在[壳机器表](../../crates/mw-content/data/shell_machines.json)，由 `Content::load_shell` 读入、`Workshop` 与一档内容一起安装：压板、压碎、车床、拉丝、成型各 2 至 5 档与装配机 2 至 7 档按同工位配方运转，二、三档光伏与电池接入电网，另登记 0 至 7 档电缆。冶炼线的洗选机 1 至 4 档、尾砂分离机 3 至 6 档、熔炉 2 至 3 档同样按工位运转，配方在 `shard_items/ore_recipes.rs`（编号前缀 `shardm_ore_`，数量、工时与功率均待平衡）：铁、铜粉洗出粉与尾砂，尾砂补收铁粉，矿石直接熔出锭与炉渣；第二产出（尾砂、炉渣）由 `Content::load_shell` 并入机器配方，伴生与痕量没有对应物品，暂不产出。冷却器 2 至 4 档也是工场机器（配方与暂定值见 `shard_items/cooler.rs`、`content_cooler.rs`）：每块热锭（暂定新增的 `hot_iron_ingot`、`hot_copper_ingot`）耗冷却液 30 毫升、5000 毫秒，出冷却后的锭与等量暖水，冷却液与暖水是化工表末尾追加的两种流体，可接流体管；热锭暂时没有产出途径。多方块冶炼炉的控制器、炉膛与外壳、能量口按暂定蓝图（`mw_structure::smelter_blueprint`）成形后，由 `mw_mod_machine::ThermalSite` 在控制器位置生成动态炉温的炉子并从能量口取电，工位数按炉膛节数；炉子只按订单计批数，不收发物品，布局与数值见分片 `industry-structures-1` 的 README。高档设备只能接同档电缆与同档电源，没有变压块时不与一档电网互通。化工、洁净车间与装配线三类控制器按单方块近似接入：化工控制器 2 至 6 档做重油加氢裂解（氢 20 或 40 毫升），分馏塔控制器 2 至 5 档按档位当层数收集馏分，映射在[化工表](../../crates/mw-content/data/shell_chem.json)，由 `Content::load_shell_chem` 读入；洁净车间 3 至 6 档各做对应一代（二至五代）晶圆切片与制芯片（每片 7 颗，暂定），配方在 `shard_items/cleanroom_recipes.rs`；装配线 3 至 7 档跑装配机配方，同时在制批数等于档位。三者都没有结构检查，也没有洁净度升降、滤芯、门、催化床与逐段停机，这些待结构与接口设计。其余壳（端口、外壳、结构件、变压器、发电机组等）暂只放置，没有运行行为。区域物品与工厂可以分别装入。库网配方用到工厂的材料和设备。空桶是沙盒用具，旧配方需要铁板，因此保留在工厂包中。只装沙盒时可以使用空桶，工作台没有该配方。

后期（phase:later）的 18 个分组排在分组表最末，接在手摇发电机之后，前面的编号不变：工业 6 个、电力 7 个（`industry-*-later`、`power-*-later`）走同一条机器壳路径，新增 56 个分片物品与 145 个机器壳方块及放置物品（147 个壳中 `electrolyzer_t1`、`water_pump_t1` 已是旧表物品）；物流 5 个（`logistics-*-later`）的 44 个方块由 `mw_content::logistics_blocks::later_blocks` 登记为整格占位方块，放置物品同名，没有合成配方。这些方块只能放置，规则模块（`mw-gridstore`、`mw-reactor` 等的 `*_later` 模块）尚未接进运转。

工具与装备的 15 个后期分组（`tools-*-later`、`tools-misc-later-1/2`，规则模块在 `mw-items`、`mw-gear`、`mw-combat`、`mw-economy`）接在其后：107 个 `item` 条目照常追加，49 个 `block` 条目同样由 `mw_content::logistics_blocks::later_blocks` 登记为占位整格方块，放置物品同名，中文名在 `names-zh.json`；`data`、`entity`、`fluid` 条目只作规则数据，不进物品表。规则模块同样尚未接进运转。

终局与魔法分片经 `mw_content::shard_extra` 接入，分组表是 `shard_items::ENDGAME_GROUPS`（10 个分组）与 `MAGIC_GROUPS`（23 个分组：先是 7 个 -later 分组，之后按目录名升序追加其余 16 个），只含带 `item` 或 `block` 条目的分组；`fluid`、`data` 条目（流体、预设、任务、升级）不接。单机与服务端都只经 `mw-packs` 的 `endgame`、`magic` 内容声明读这两张表：`append_late_items` 在工业分片之后先追加终局、再追加魔法的 98 + 180 个 `item` 条目物品，再追加 149 + 126 个 `block` 条目的同名放置物品（共 553，无配方）；`BlockStage::Tail` 在物流方块之后登记同样的 275 个占位整格方块（只能放置，外观是资源包里按键名查的占位贴图，中文名在 `names-zh.json`）。魔法的 `essence_pot`、`infusion_pedestal_center`、`infusion_pedestal_side` 三个方块由 `mw-mod-magic` 声明句柄，分片里的同名条目跳过（`shard_extra::DECLARED_BY_MODULE`），不登记也不追加放置物品，所以魔法方块为 129 - 3 = 126 个。两个包随工厂开关一起装配（`PackConfig::enabled_ids` 的工厂组为七个包），握手与存档的包记录里各列一项。规则模块（`mw-endgame`、`mw-magic`、`mw-rites`、`mw-gear` 等的 `*_later` 模块）尚未接进运转。

[`Catalog::append`](../../crates/mw-items/src/catalog.rs) 接受两份 JSON 文本，顶层分别为 `{"items":[...]}` 和 `{"recipes":[...]}`，允许空列表。重复键、格式错误或无效分段会拒绝整次追加。`build` 最后统一分配编号，校验堆叠上限与配方引用，构造正向及反向索引。若缺少某个包所需的物品，装配失败。不要将不完整的表交给存档读取器，也不要按另一套组合的数字编号读取背包。

新包默认追加到表尾。迁移历史数据时，旧表可能交错排列。可在文件顶层给出 `"insert_before":[{"through":"circuit","before":"glass"}]`。这会将新表开头至 `circuit` 的连续行插在已有 `glass` 前，下一段从上段之后开始，最后未指定的行仍追加到末尾。物品和配方各自分段。独立单表读取器拒绝这种声明，以免忽略顺序约束。

### 加底座物品

底座的物品和配方在 `crates/mw-sandbox/data/themes/` 下按主题分文件，例如 `building.json`（建筑）、`signal.json`（信号电路）、`tools.json`（工具）。加一件物品只改它所属的主题文件：

- `items` 写物品，`recipes` 写配方。没有配方的物品在 `sources` 里写明来处，例如“钓鱼”。
- 不用改任何测试里的数量，内容包的物品、方块和配方也一样。测试核对的是登记表里的每一条都装进了游戏。
- 新主题：新建文件，并在 [`themes.rs`](../../crates/mw-sandbox/src/themes.rs) 的列表末尾加一行。合并按列表顺序，编号随之而定。
- 删除或改名已有物品时，同时改 `crates/mw-sandbox/tests/known_items.txt`。这份名单只防误删，加物品不用改。
- 内容包另有三份同类名单：`crates/mw-content/tests/` 下的 `known_items.txt`、`known_recipes.txt`，和 `client/play/tests/known_names.txt`。删除或改名时才改；新加的条目可以补进去，补了才防得住以后误删。

图标、中英文名称和方块外观仍在资源包里，漏掉会由对应检查报错。

### 加整件放下的大型设备

厂房工位、工序段这类整件放下的设备，每个主题一张表。加一批只改自己的文件：

1. 写 `crates/mw-content/src/主题_items.rs`：设备的编号、中文名和配料写进 `[Entry; N]` 表，厂内流转的中间料写进 `[Good; N]` 表，最后导出 `TOPIC`。
2. 在 `crates/mw-content/src/lib.rs` 加一行 `mod`，在 `whole_machines.rs` 的 `TOPICS` 按名字加一行。

方块、物品、配方、玩法包、资源包外观和数量测试都从这张总表读，不用再改 `shard_extra.rs`、`endgame.rs`、`pack_shell_blocks.py`、`pack_registry_order.rs`。图标想用专门的画法，在 `tools/pack_plant_rules.py` 或 `tools/pack_tech_rules.py` 加一行；不写就用通用机壳。

### 加机器造型

机器的立体造型和占格也按主题分文件，加一组机器只新增文件，不改任何公共清单：

1. 写 `tools/pack_rigs_主题.py`。`RIGS` 是造型名到制作函数，`BLOCKS` 是方块名到造型名。由客户端代码自己摆放的部件写进 `LOOSE`。
2. 占格默认是整个外框。大件写 `CELLS = "shape"`，只占机身填到的格子；有原地转动的滚筒写 `"spun"`；方块由别的模块登记占格时写 `None`。外框里要空出的格子写进 `GAPS`。字段说明见 [`pack_rig_topics.py`](../../tools/pack_rig_topics.py)。
3. 造型就是碰撞：静止的部件看着多大就挡多大，人能站上去、从底下走过去，准星也只点得到有东西的地方。
   - 梯子用 `pack_rig_kit.py` 的 `ladder`，部件带 `"use": "climb"`，贴着往前走就能爬。顶端和要上的平台齐平。
   - 只是装饰、不该绊人的部件用 `trim` 包一层，带 `"use": "trim"`。
   - 会移动的部件不挡人，准星在它停着的位置点得中；只在运转时出现的部件既不挡人也点不中；原地转的滚筒照圆筒挡。
   - 走道净宽至少 `ROOM`（14，即 0.875 格）。圆平台的护栏用 `ring_rail`，梯子口写进 `gates`。
4. 在仓库根目录跑 `python3 tools/gen_bodies.py` 和 `python3 tools/gen_default_pack.py`，提交新生成的 `crates/mw-machine/data/bodies/主题.txt`、`crates/mw-machine/data/shapes/主题.txt` 和 `assets/packs/default/models/rigs/主题.json`，以及 `blocks.json` 里自己的机器。
5. 本机跑 `cd tools && python3 -m unittest test_rigs test_pack_deps test_bodies test_pack_surfaces`。这几项要装 Pillow，自动检查里会跳过。

两个主题写了同一个方块名或造型名，脚本会报错。用到新的 `rig_*` 贴图时，还要给 `assets/packs/modern` 补上同名贴图。

## 方块与世界生成

1. 先调用 `mw_worldgen::Palette::register(&mut registry)`，保留原地形编号。
2. 基础沙盒调用 `mw_sandbox::blocks::register_basic_blocks(&mut registry)`，含建材、五个火把朝向、工作台、熔炉和普通箱子，共 11 个编号。完整试玩在此步改用 `mw_machine::register_machine_blocks(&mut registry)`，这个入口已把基础建材和家具穿插在历史位置。两个入口只能选一个。
3. 启用库网时调用 `mw_vault::register_vault_blocks(&mut registry)`。桌面在此之后登记窑炉部件并应用资源包模型。`Registry::texture_slots` 提供批量分配器，按六面布局分配逻辑纹理，溢出时返回错误。
4. 保留桌面世界的矿种顺序，使用 `palette.with_rare_ores(mw_vault::vault_ores(&registry)?)`。矿种索引参与选址。无窗口扩展预设沿用自己的区块生成版本与登记顺序，见[生成器装配](../../crates/mw-mod-worldext/src/generators.rs)。

## 回归依据

- [旧物品与配方](../../crates/mw-content/tests/legacy_catalog.rs)按提交 `3653bfa` 的四张表直接拼接，逐项核对编号、字段、材料反查与存档重读。
- [方块表](../../crates/mw-mod-worldext/tests/legacy_blocks.rs)逐行核对同一提交中的 142 个非地形方块，包括六面纹理、碰撞、遮挡、支撑、交互、发光与破坏时间。
- [跨区块矿团](../../crates/mw-mod-worldext/tests/legacy_ores.rs)以种子 `-173` 逐格核对四个完整区块，包含负坐标、普通和充能两种矿团。
- 这些基线用于核对变更前的表序。修改内容时应单独说明兼容策略与新预期，避免以当前实现覆盖旧基线。
