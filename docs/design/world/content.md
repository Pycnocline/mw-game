# 世界与采掘类 · 详细内容清单

**状态**　提案，待维护者确认。关联任务 #161。本清单对应设计类别“世界”，覆盖 `docs/design/world/` 下全部 16 篇（`terrain-generation.md`、`biome-catalog.md`、`region-ore-tables.md`、`survey-map.md`、`excavation-rig.md`、`remote-extractor.md`、`orbital-mining.md`、`underground-fluids.md`、`region-access.md`、`region-environments.md`、`mobile-stations.md`、`gate-network.md`、`gated-realm.md`、`frontier-islands.md`、`deep-ruins.md`、`pocket-plots.md`），以及[决策 0004](../../decisions/0004-progression.md) 第 5 节“资源与大型设备”。矿床、探测与选矿的规则以 `docs/design/industry-core/ore.md` 为准，本清单只登记其方块与设备的 id。

清单的目的是列全“我们需要的”内容，不是照搬任何参考作品。名称、档位与作用均为 mw-game 自己的设计，仅供评审，最终数值以各篇和后续实现任务为准。

## 约定

**ID。** 全部使用 `base:xxx`，小写字母加下划线，全局唯一。方块、物品、流体共用同一命名空间，不得重名。已登记的 id（见 `assets/packs/default/blocks.json` 与 `crates/mw-worldgen/src/palette.rs`）原样沿用，在“一句话作用”前标注【已登记】。本清单新增的 id 均为提议，登记前须在 `blocks.json` 或物品表里查重。

**档位。** 表中“档位”列一律指最低能级，取 0 至 7（与 `../power/README.md` 的八级表对齐）。带档位的设备 id 加后缀 `_t0` … `_t7`，后缀即该件的最低能级。一行写成 `base:xxx_t{N}` 并给出档位范围，表示按范围逐级各有一个 id。探测器、钻机、采掘平台等本身分级的设备，后缀取其设备等级，等级与能级的对应见各行说明。档位写“—”表示不分档。

**矩阵压缩。** `{a,b,c}` 表示依次展开为 `a`、`b`、`c` 三个 id。数量汇总按展开后的个数计。

**来源篇。** 给出设计依据所在的文件名。“补”表示设计文档隐含需要、但未单列的必需内容，由本清单补全。

**不含。** 储运管线、线缆、通用工具、供电与发电设备、化工设备、研究与自动合成设备都属于其他类别，只在“与其他类的交界”中说明，不在此重复登记。

## 1. 地形与基础方块

本土已有 id 先列出，外域与特殊区域的地表、岩层各补一组。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:stone` | 石头 | — | 【已登记】本土基岩以上的主体岩层。 | terrain-generation |
| `base:dirt` | 泥土 | — | 【已登记】草地与林地下的土层。 | terrain-generation |
| `base:grass` | 草方块 | — | 【已登记】温润草原等气候带的地表。 | biome-catalog |
| `base:sand` | 沙 | — | 【已登记】河岸与荒漠地表，可熔制玻璃。 | terrain-generation |
| `base:red_sand` | 红沙 | — | 【已登记】赤砂带地表。 | biome-catalog |
| `base:gravel` | 砂砾 | — | 【已登记】河床与崖脚堆积层。 | terrain-generation |
| `base:water` | 水 | — | 【已登记】水源，起步区检查与洗选用水都依赖它。 | terrain-generation |
| `base:snow` | 雪 | — | 【已登记】冻原地表。 | biome-catalog |
| `base:log` | 原木 | — | 【已登记】树木主干。 | terrain-generation |
| `base:leaves` | 树叶 | — | 【已登记】树冠。 | terrain-generation |
| `base:bedrock` | 基岩 | — | 【已登记】区域底层，不可破坏，采掘平台到此为止。 | excavation-rig |
| `base:basalt` | 玄武岩 | — | 【已登记】深层岩与熔渣地貌的主体。 | terrain-generation |
| `base:rock` | 岩块 | — | 【已登记】崖壁与台地的裸露岩体。 | terrain-generation |
| `base:rubble` | 碎石堆 | — | 【已登记】遗迹塔基残骸与采掘回收的散料。 | deep-ruins |
| `base:planks` | 木板 | — | 【已登记】最早期的建造与合成材料。 | terrain-generation |
| `base:glass` | 玻璃 | — | 【已登记】密封舱观察窗与温室外壳的基础。 | region-environments |
| `base:clay` | 黏土 | — | 河床底层，烧制砖与早期坩埚。 | terrain-generation |
| `base:silt` | 淤泥 | — | 湿地与河口沉积，洗选后得细砂。 | terrain-generation |
| `base:ice` | 冰 | — | 冻原水面与冰川，融化得水。 | biome-catalog |
| `base:permafrost` | 冻土 | — | 冻原地表下一层，挖掘较慢。 | biome-catalog |
| `base:limestone` | 石灰岩 | — | 中层沉积岩，破碎得石粉，是回填料的来源之一。 | excavation-rig |
| `base:sandstone` | 砂岩 | — | 荒漠与赤砂带下的沉积岩。 | biome-catalog |
| `base:moss_stone` | 苔石 | — | 湿润地貌的岩面，装饰兼作遗迹外观。 | deep-ruins |
| `base:topsoil_loam` | 沃壤 | — | 蒸林带与草原的肥沃表土，利于移栽植物特产。 | biome-catalog |
| `base:regolith_t{1,2,3}` | 近外域风化层 | 1 | 近外域地表，按通行等级 1、2、3 各一种外观：灰壤、赭壤、黛壤。 | region-environments |
| `base:slag_rock` | 熔渣岩 | 2 | 远外域炽热地貌的地表与岩层。 | region-environments |
| `base:glassy_rock` | 晶化岩 | 3 | 深外域岩层，表面带晶膜。 | region-environments |
| `base:vacuum_dust` | 真空尘 | 2 | 无气压区域的表层尘土，不长植物。 | region-environments |
| `base:clump_rock` | 矿团岩 | 3 | 碎石带悬空矿团的主体岩，每团 20 至 80 块。 | region-ore-tables |
| `base:clump_crust` | 矿团壳 | 3 | 矿团外层的薄壳，开采后露出矿体。 | region-ore-tables |
| `base:reef_crystal_rock` | 晶簇浮礁岩 | 4 | 晶簇浮礁的主体。 | frontier-islands |
| `base:reef_slag_rock` | 熔渣浮礁岩 | 4 | 熔渣浮礁的主体。 | frontier-islands |
| `base:reef_tundra_soil` | 苔原浮礁土 | 4 | 苔原浮礁的表土。 | frontier-islands |
| `base:reef_bridge_plank` | 礁间栈桥板 | 4 | 浮礁之间搭桥用的轻质桥面。 | frontier-islands |
| `base:realm_ground_{1,2,3,4,5,6}` | 秘境封印区地表 | 3 | 六个封印区各一种地表，外观区分区位。 | gated-realm |
| `base:realm_seal_stone` | 封印石 | 3 | 未解封区域边缘的界石，只提示、不伤害。 | gated-realm |
| `base:realm_gate_frame` | 秘境入口框 | 3 | 用能级 3 材料开启秘境的入口结构件。 | gated-realm |
| `base:realm_gate_core` | 秘境入口核心 | 3 | 入口框中央，供入口激活材料。 | gated-realm |
| `base:ruin_brick` | 遗迹砖 | 0 | 地下遗迹的墙体。 | deep-ruins |
| `base:ruin_brick_cracked` | 裂纹遗迹砖 | 0 | 遗迹的破损墙体，纯外观。 | deep-ruins |
| `base:ruin_floor` | 遗迹地砖 | 0 | 遗迹地面。 | deep-ruins |
| `base:ruin_pillar` | 遗迹柱 | 0 | 遗迹承重柱，外观。 | deep-ruins |
| `base:ruin_door_t{1,2,3}` | 遗迹封门 | 1 | 遗迹第 2、3、4 层的封门，分别需要能级 1、2、3 的切割工具。 | deep-ruins |
| `base:ruin_marker` | 塔基残标 | 0 | 地表的残破塔基，标记遗迹入口。 | deep-ruins |
| `base:ruin_stair` | 遗迹阶梯 | 0 | 各层之间的下行通道。 | deep-ruins |
| `base:ruin_chest` | 遗迹储物箱 | 0 | 放置残存设备与档案的固定容器，内容由种子与坐标决定。 | deep-ruins |
| `base:ruin_dismantler` | 拆解台 | 0 | 把残存设备拆为材料，返还配方材料的一半，按微份计。 | deep-ruins |
| `base:plot_floor` | 地块平地层 | 1 | 试验地块的平地层，可选 1 至若干层。 | pocket-plots |
| `base:plot_boundary` | 地块边界 | 1 | 64 × 64 × 64 地块的不可破坏边界。 | pocket-plots |
| `base:void_fill` | 地块空域 | 1 | 空地块的底面标记，不可交互。 | pocket-plots |

## 2. 地貌带与特产

每个地貌带至多一种特产，且必须进入某条配方（`biome-catalog.md` 的数据检查）。下表列出本土 5 × 5 气候表需要的地貌带方块，以及各外域的地貌带特产。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:specialty_red_crystal` | 赤晶簇 | 0 | 【已登记】赤砂带（温度 4、湿度 0）的晶簇特产，只能开采，靠晶核持续生长。 | biome-catalog |
| `base:specialty_resin_vine` | 胶汁藤 | 0 | 【已登记】蒸林带（温度 4、湿度 3）的植物特产，割取得胶汁，可移栽。 | biome-catalog |
| `base:specialty_frost_moss` | 霜苔 | 0 | 【已登记】冻原（温度 1、湿度 1）的特产，低温反应的原料。 | biome-catalog |
| `base:crystal_seed` | 晶核 | 0 | 晶簇类特产的生长核，保底与持续采集的依据。 | biome-catalog |
| `base:planter_bed` | 移栽床 | 1 | 把植物特产移栽成持续产出的设施，只在允许的区域有效。 | biome-catalog |
| `base:biome_surface_{highland,riverbank,wetland,gravel_flat,snow_ridge,dry_steppe,boreal}` | 补充地貌带地表 | 0 | 其余 5 × 5 格补齐所需的七种无特产地表，只换外观与地表方块。 | biome-catalog |
| `base:log_{birch,pine,steam}` | 地貌带原木 | 0 | 白桦、松、蒸林三种树的原木，与 `base:log` 并列，按地貌带分布。 | biome-catalog |
| `base:leaves_{birch,pine,steam}` | 地貌带树叶 | 0 | 与上述三种原木对应的树叶。 | biome-catalog |
| `base:shrub` | 灌木 | 0 | 草原与荒原的低矮植物，纯外观。 | biome-catalog |
| `base:reed` | 芦苇 | 0 | 河岸与湿地植物，指示水源。 | terrain-generation |
| `base:specialty_near_{spore_bloom,rime_flower}` | 近外域植物特产 | 1 | 近外域两个地貌带各一种植物特产，可在本土移栽床中试种。 | region-ore-tables |
| `base:specialty_far_{ash_cap,slag_bloom}` | 远外域特产 | 2 | 炽热与稀薄环境下的特产，只能当地采集。 | region-ore-tables |
| `base:specialty_deep_glow_lichen` | 辉苔 | 3 | 深外域特产，辐照环境下生长。 | region-ore-tables |
| `base:specialty_reef_{crystal,slag,tundra}` | 浮礁特产 | 4 | 三类浮礁各一种特产。 | frontier-islands |
| `base:specialty_realm_{1,2,3,4,5,6}` | 封印区特产 | 3 | 每个封印区一种外面没有的特产，解封后可开采，可装矿根钻机。 | gated-realm |

## 3. 矿石、矿根与矿床标记

主矿与伴生矿沿用现有 8 种加 gold、lead，另补银、外域特产矿与碎石带矿。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:ore_iron` | 铁矿 | 0 | 【已登记】本土主矿。 | region-ore-tables |
| `base:ore_copper` | 铜矿 | 0 | 【已登记】本土主矿。 | region-ore-tables |
| `base:ore_coal` | 煤 | 0 | 【已登记】燃料与碳源。 | region-ore-tables |
| `base:ore_tin` | 锡矿 | 0 | 【已登记】青铜与焊料原料。 | region-ore-tables |
| `base:ore_zinc` | 锌矿 | 0 | 【已登记】黄铜与镀层原料。 | region-ore-tables |
| `base:ore_nickel` | 镍矿 | 1 | 【已登记】合金与磁性材料。 | region-ore-tables |
| `base:ore_sulfur` | 硫矿 | 1 | 【已登记】痕量矿，化工原料。 | region-ore-tables |
| `base:ore_quartz` | 石英矿 | 1 | 【已登记】痕量矿，晶体与玻璃原料。 | region-ore-tables |
| `base:ore_gold` | 金矿 | 1 | 【已登记】电子触点与装饰。 | region-ore-tables |
| `base:ore_lead` | 铅矿 | 1 | 【已登记】屏蔽层与电池原料。 | region-ore-tables |
| `base:ore_silver` | 银矿 | 2 | 补：材料表已有银，需要对应矿源。 | region-ore-tables |
| `base:ore_root_{0,1,2,3,4}` | 矿根 | 0 | 【已登记】矿床中心不可开采的一块，装钻机后永续产出，五种对应默认矿床表。 | ore |
| `base:ore_root_{5,6,7,8,9,10,11}` | 外域矿根 | 1 | 补：近外域 2、远外域 2、深外域 2、浮礁 1 的矿根，各区域矿床表引用。 | region-ore-tables |
| `base:ore_titanium` | 钛矿 | 1 | 近外域特产金属矿，二级远行舱的组件原料。 | region-access |
| `base:ore_tungsten` | 钨矿 | 2 | 远外域特产金属矿，三级远行舱的组件原料。 | region-access |
| `base:ore_iridium` | 铱矿 | 3 | 深外域特产金属矿，能级 6、7 设备的原料。 | region-ore-tables |
| `base:ore_reef_crystal` | 浮礁晶矿 | 4 | 晶簇浮礁的矿物，随浮礁晶簇生长。 | frontier-islands |
| `base:ore_reef_slag` | 浮礁渣矿 | 4 | 熔渣浮礁的矿物。 | frontier-islands |
| `base:ore_realm_{1,2,3,4,5,6}` | 封印区矿 | 3 | 六个封印区各一种矿，与 `specialty_realm_*` 对应，矿根钻机可持续采。 | gated-realm |
| `base:ore_clump_{a,b,c,d}` | 碎石带矿团矿 | 3 | 矿团类型 A 至 D 的主矿，不带矿根。 | region-ore-tables |
| `base:ore_scatter_{home,near,far,deep,belt}` | 零散矿点 | 0 | 每柱每深度带固定数量，开采得 1 块该区域痕量矿，不随机。 | region-ore-tables |
| `base:outcrop_{iron,copper,coal,tin,zinc,nickel,sulfur,quartz,gold,lead,silver}` | 露头 | 0 | 矿床正上方的地表提示方块，外观提示主矿，供起步区检查与首件找矿。 | ore |
| `base:outcrop_generic` | 通用露头 | 0 | 主矿尚未勘测到时的中性外观。 | survey-map |

## 4. 采掘与探测设备

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:detector_t{1,2,3}` | 矿床探测器 | 1–3 | 一、二、三级，范围 48、96、160 格，分别显示位置与主矿、完整成分、剩余块数与矿根位置，自动写入勘测图层。 | ore |
| `base:detector_handheld` | 手持探测仪 | 1 | 随身版一级探测，挖隧道时用。 | ore |
| `base:remote_survey_array` | 远程勘探阵列 | 5 | 覆盖未加载区域的勘探设施，是 ore.md 的待确认项之一。 | ore |
| `base:drill_t{1,2,3}` | 矿根钻机 | 1–3 | 装在矿根上永续产出，一、二、三级每 10、5、2.5 秒 1 块。 | ore |
| `base:drill_t{4,5,6}` | 高阶矿根钻机 | 4–6 | 补：规模供应阶段的高速钻机，序列规则不变。 | ore |
| `base:drill_mount` | 钻机底座 | 1 | 钻机与矿根之间的固定件，输出口所在。 | ore |
| `base:rig_t{2,4,6}` | 采掘平台 | 2–6 | 覆盖半径 4、8、16，每块 1、0.5、0.25 秒，逐层向下，只采矿体。 | excavation-rig |
| `base:rig_frame` | 平台框架 | 2 | 采掘平台的结构件，可扩展覆盖。 | excavation-rig |
| `base:rig_backfill_head` | 回填头 | 2 | 开启回填后在采走的位置放填料，缺料记入待回填清单。 | excavation-rig |
| `base:rig_drillfluid_port` | 钻液口 | 2 | 接钻液，每 20 块消耗 1 份。 | excavation-rig |
| `base:rig_output_port` | 平台输出口 | 2 | 原矿块输出到选矿链，不在平台内倍增。 | excavation-rig |
| `base:rig_controller` | 平台控制器 | 2 | 记录当前层、阶段与每层原始矿体位置，提示“矿体已清空”。 | excavation-rig |
| `base:extractor_controller` | 萃取塔控制器 | 6 | 只计入勘测到完整成分的矿床类型，能级 6 每 2 秒 1 块、能级 7 每 1 秒 1 块。 | remote-extractor |
| `base:extractor_casing_t{6,7}` | 萃取塔外壳 | 6–7 | 结构外壳，两档。 | remote-extractor |
| `base:extractor_io` | 萃取塔输出口 | 6 | 产出矿石的出口。 | remote-extractor |
| `base:extractor_power_port` | 萃取塔能量口 | 6 | 接入高功率电网。 | remote-extractor |
| `base:extractor_medium_port` | 萃取塔介质口 | 6 | 接定向介质，每 10 块耗 1 份。 | remote-extractor |
| `base:lift_core` | 升降塔主体 | 7 | 连接地面与轨道的巨型结构控制核心。 | orbital-mining |
| `base:lift_shaft` | 升降塔身 | 7 | 塔身标准段。 | orbital-mining |
| `base:lift_module_slot` | 模块槽 | 7 | 每个模块槽装一个功能模块。 | orbital-mining |
| `base:lift_collector` | 采集模块 | 7 | 每个提供 1 个工位，设定作业距离 1 至 100，每趟往返 2d + 20 秒，带回 64 块。 | orbital-mining |
| `base:lift_distance_panel` | 距离面板 | 7 | 设定距离，直接列出候选矿团类型、每轮比例与成分。 | orbital-mining |
| `base:lift_output_port` | 升降塔输出口 | 7 | 矿块送回地面的出口。 | orbital-mining |
| `base:lift_power_port` | 升降塔能量口 | 7 | 接入电网。 | orbital-mining |
| `base:pump_manual` | 手动泵 | 1 | 地表浅田的手动抽取，满足第一批化工配方。 | underground-fluids |
| `base:pump_t{2,3,4,5,6}` | 电动抽取机 | 2–6 | 在流体田上连续抽取，每 10 秒一个周期，多台按编号升序结算。 | underground-fluids |
| `base:pump_pad` | 抽取底座 | 2 | 抽取机与流体田之间的接口件，保证每田设备编号稳定。 | underground-fluids |
| `base:field_gauge` | 流体田读数仪 | 1 | 显示当前产率、储量比例与降到维持产量的预计周期。 | underground-fluids |

## 5. 星球、区域与远行设施

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:capsule_t{2,3,4}` | 远行舱 | 2–4 | 通行等级 1、2、3 各一种，后缀即所需能级 L+1；等级低于目标区域通行等级时不能前往。 | region-access |
| `base:capsule_hull_t{2,3,4}` | 远行舱壳体组件 | 2–4 | 补：远行舱的结构组件，其中一项材料只产自通行等级 L−1 的外域。 | region-access |
| `base:capsule_core_t{2,3,4}` | 远行舱导航核心 | 2–4 | 补：飞行控制组件，读取信标。 | region-access |
| `base:capsule_tank_t{2,3,4}` | 远行舱燃料仓 | 2–4 | 补：容纳航段燃料，出发前预览往返燃料。 | region-access |
| `base:capsule_cargo_t{2,3,4}` | 远行舱货舱 | 2–4 | 补：载货份数影响燃料，每 100 份一档。 | region-access |
| `base:launch_pad_t{2,3,4}` | 发射台 | 2–4 | 补：远行舱起降平台，与货运发射台区分。 | region-access |
| `base:beacon` | 信标 | 2 | 外域落点，首次前往落在默认着陆点，玩家另建信标后可选。 | region-access |
| `base:landing_default` | 默认着陆点 | 2 | 每个区域的首次到达点。 | region-access |
| `base:cargo_launcher` | 货运发射台 | 4 | 每 600 秒发射一舱，舱容 400 份，飞行 60 秒 × 航段数，不占电力。 | region-access |
| `base:cargo_receiver` | 货运接收台 | 4 | 本土接收端，仓满时货舱停靠并保留在途。 | region-access |
| `base:cargo_pod` | 货舱 | 4 | 货运发射的一次性运输单元，订单里显示预计到达时刻。 | region-access |
| `base:cargo_queue_panel` | 在途面板 | 4 | 补：订单面板里显示每批货物在哪里的界面方块。 | region-access |
| `base:station_core` | 轨道站核心 | 5 | 轨道站的控制核心，保存轨道位置、设备批次与库存。 | mobile-stations |
| `base:station_hull` | 站体方块 | 5 | 站体结构，每块计 1 点质量。 | mobile-stations |
| `base:station_thruster_t{5,6,7}` | 推进单元 | 5–7 | 每个推力 10，总推力不低于质量的 1/50 才能起航。 | mobile-stations |
| `base:station_fuel_tank` | 站用燃料箱 | 5 | 每航段燃料 ⌈质量 ÷ 20⌉。 | mobile-stations |
| `base:station_dock` | 站内对接口 | 5 | 接收发往站点的货舱，航行中货物计为在途。 | mobile-stations |
| `base:station_shuttle` | 地表往返梭 | 5 | 轨道站与下方地表之间往返，单程燃料 20。 | mobile-stations |
| `base:station_thrust_gauge` | 推力读数 | 5 | 补：显示“还差多少推力”的提示件。 | mobile-stations |
| `base:gate_frame_t5` | 跃迁门框架 | 5 | 大型结构，两端都由玩家亲自建造。 | gate-network |
| `base:gate_controller` | 跃迁门控制器 | 5 | 显示本门地址，拨号 5 秒，开门能量 2,000 + 1,000 × 航段数。 | gate-network |
| `base:gate_dial_pad` | 拨号台 | 5 | 输入已记录的地址，未知地址不扣能量。 | gate-network |
| `base:gate_power_port` | 跃迁门能量口 | 5 | 主叫端付能量，每秒预留 10。 | gate-network |
| `base:gate_cargo_port` | 跃迁门物流口 | 5 | 每秒最多 20 份，每秒一批原子结算。 | gate-network |
| `base:gate_receive_only_switch` | 只收货开关 | 5 | 被叫端设为只接收货物、不接收人员。 | gate-network |
| `base:gate_pass_zone` | 通过区 | 5 | 人员通过的有效区域。 | gate-network |
| `base:gate_address_book` | 地址簿 | 5 | 记录已见过的门地址，不能由坐标推算。 | gate-network |

## 6. 防护与环境装备

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:suit_core` | 防护服主体 | 2 | 提供环境额度上限 600，在户外每秒消耗，在舱内每秒恢复 20。 | region-environments |
| `base:suit_insulation` | 隔热部件 | 2 | 抵消温度带不匹配的 1 级。 | region-environments |
| `base:suit_seal` | 密封部件 | 2 | 抵消气压不匹配的 1 级。 | region-environments |
| `base:suit_shield_t{1,2,3}` | 屏蔽部件 | 1–3 | 抵消辐照 1、2、3 级，缺少的级数计入消耗。 | region-environments |
| `base:suit_helmet` | 面罩 | 2 | 补：防护服的头部模型件，外观与额度显示。 | region-environments |
| `base:suit_gauge` | 额度表 | 2 | 补：显示额度、每秒消耗与还能停留多久。 | region-environments |
| `base:suit_recharge_pack` | 额度补充包 | 3 | 补：户外补充少量额度，不改变上限。 | region-environments |
| `base:capsule_homing` | 回舱信号器 | 2 | 补：额度为 0 时自动返回最近舱室的触发件，背包原样保留。 | region-environments |
| `base:cut_tool_t{1,2,3}` | 切割工具 | 1–3 | 打开遗迹第 2、3、4 层封门，能级决定能开哪一层。 | deep-ruins |
| `base:handheld_tap` | 手持汲能器 | 3 | 给远方小型设备临时供电，p = r 时可无限持续。 | frontier-islands |
| `base:reef_hopper` | 短程载具 | 4 | 补：浮礁之间往返的载具，无敌对生物、无坠落惩罚。 | frontier-islands |

## 7. 外域设备适配与密封舱

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:adapter_insulation` | 隔热套 | 2 | 设备适配炽或寒的温度带，缺则不能开工。 | region-environments |
| `base:adapter_sealed` | 密封壳 | 2 | 设备适配无或稀的气压。 | region-environments |
| `base:adapter_shield_t{1,2,3}` | 屏蔽层 | 1–3 | 设备适配辐照 1、2、3 级，密封舱内设备只需此项。 | region-environments |
| `base:adapter_slot` | 适配槽 | 2 | 补：设备上放适配件的槽位，界面列出缺哪一项、差几级。 | region-environments |
| `base:hab_wall` | 舱壁 | 2 | 围成密封舱的墙体方块。 | region-environments |
| `base:hab_window` | 舱窗 | 2 | 透光的舱壁变体。 | region-environments |
| `base:hab_airlock` | 气闸门 | 2 | 人员进出，保持密封判定。 | region-environments |
| `base:hab_door_big` | 大型货门 | 3 | 补：让载具与货物进出而不破坏密封。 | region-environments |
| `base:hab_seal_check` | 密封检测器 | 2 | 补：舱壁被拆或断供时显示失密封位置。 | region-environments |
| `base:hab_gas_supply` | 供气机 | 2 | 每分钟每 100 格体积消耗 1 份气源。 | region-environments |
| `base:hab_gas_tank` | 气源罐 | 2 | 存放气源。 | region-environments |
| `base:hab_gas_separator_t{3,4,5}` | 气体分离器 | 3–5 | 就地从当地流体产出气源。 | underground-fluids |
| `base:hab_core` | 舱室核心 | 2 | 补：记录体积、气源与密封状态的控制件。 | region-environments |
| `base:hab_light` | 舱内灯 | 2 | 补：基础照明。 | region-environments |
| `base:hab_pressure_port` | 压力接口 | 2 | 补：接管道与线缆穿墙而不破坏密封。 | region-environments |

## 8. 秘境、试炼与能量簇

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:trial_altar_{1,2,3,4,5,6}` | 试炼台 | 3 | 每个封印区一座，任意连续 300 秒内交付规定数量物品即解封。 | gated-realm |
| `base:trial_input_port` | 试炼台输入口 | 3 | 物流送来或手工放入，窗口为 (t − 300, t]。 | gated-realm |
| `base:trial_progress_panel` | 试炼进度面板 | 3 | 显示当前窗口内的累计数与还差多少。 | gated-realm |
| `base:offering_altar_{1,2,3,4,5,6}` | 供奉台 | 3 | 解封后由试炼台转换，交付规定数量换一份当区特产的精炼品。 | gated-realm |
| `base:realm_beacon` | 秘境入口信标 | 3 | 补：入口激活后在本土留下的标记，列出已解封区数量。 | gated-realm |
| `base:realm_seal_aura` | 封印标记 | 3 | 未解封区边缘的提示，不造成伤害。 | gated-realm |
| `base:energy_cluster_{crystal,slag,tundra}` | 能量簇 | 4 | 固定世界方块，容量 C 与恢复速率 r 由数据给出，不永久损坏。 | frontier-islands |
| `base:energy_cluster_tap_t{4,5,6}` | 汲能器 | 4–6 | 放在能量簇旁以速率 p 向电网输出，p > r 时储能下降，降到 0 后输出 r。 | frontier-islands |
| `base:energy_cluster_gauge` | 簇读数仪 | 4 | 补：显示储能、恢复速率与预计何时降到恢复速率。 | frontier-islands |
| `base:reef_lantern` | 浮礁信标灯 | 4 | 补：标出浮礁边界与可搭桥点。 | frontier-islands |
| `base:reef_anchor` | 浮礁锚点 | 4 | 补：固定建造的锚，避免浮礁漂移带来的坐标误差。 | frontier-islands |

## 9. 试验地块与勘测

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:plot_door` | 地块门 | 1 | 基地内进出试验地块的入口。 | pocket-plots |
| `base:plot_locker` | 寄存柜 | 1 | 进入时存放真实随身物品，离开时原样归还。 | pocket-plots |
| `base:plot_virtual_bin` | 虚拟料箱 | 1 | 领取任意自己在主世界至少真实生产过一次的材料，数量不限。 | pocket-plots |
| `base:plot_virtual_power` | 虚拟电源 | 1 | 设定供电等级与可用功率，模拟不同电网。 | pocket-plots |
| `base:plot_exit_filter` | 出口过滤 | 1 | 离开时移除虚拟物品并提示移除了什么。 | pocket-plots |
| `base:plot_report_panel` | 产能报告面板 | 1 | 地块内订单给出首批交付、整单交付、峰值功率与总能耗。 | pocket-plots |
| `base:blueprint` | 蓝图 | 1 | 把地块里的设备布局导出，在主世界按真实材料建造。 | pocket-plots |
| `base:blueprint_table` | 蓝图台 | 1 | 补：导出与读取蓝图的工作台。 | pocket-plots |
| `base:survey_scroll` | 勘测卷 | 0 | 拷贝某时刻的勘测图层，读入时按取较高知识等级、较晚读数的规则合并。 | survey-map |
| `base:ruin_archive` | 遗迹档案 | 0 | 读取后在勘测图层上标出附近 3 个矿床的位置与主矿。 | deep-ruins |
| `base:survey_table` | 勘测台 | 0 | 补：读写勘测卷、查看合并结果的桌面方块。 | survey-map |
| `base:survey_map_item` | 勘测图 | 0 | 补：随身查看勘测图层的物品，单人游戏直接显示在地图上。 | survey-map |
| `base:team_beacon` | 队伍图层信标 | 0 | 补：多人游戏中同队图层自动合并的标识。 | survey-map |

## 10. 资源物品

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:item_ore_chunk_{iron,copper,coal,tin,zinc,nickel,sulfur,quartz,gold,lead,silver}` | 原矿块 | 0 | 开采得到，每块当量 330 微份，交给选矿链。 | excavation-rig |
| `base:item_ore_chunk_{titanium,tungsten,iridium}` | 外域原矿块 | 1 | 三种外域特产金属矿的原矿块。 | region-ore-tables |
| `base:item_ore_chunk_{reef_crystal,reef_slag}` | 浮礁原矿块 | 4 | 浮礁矿物的原矿块。 | frontier-islands |
| `base:item_ore_chunk_realm_{1,2,3,4,5,6}` | 封印区原矿块 | 3 | 封印区特产矿。 | gated-realm |
| `base:item_ore_chunk_clump_{a,b,c,d}` | 矿团矿块 | 3 | 碎石带与升降塔采得的矿块。 | orbital-mining |
| `base:item_stone_powder` | 石粉 | 0 | 破碎机副产物，1 份压成 1 块回填料。 | excavation-rig |
| `base:item_backfill` | 回填料 | 2 | 由石粉压成，平台回填竖井用。 | excavation-rig |
| `base:item_drillfluid` | 钻液 | 2 | 平台每 20 块消耗 1 份，按微份累计。 | excavation-rig |
| `base:item_drill_bit` | 钻头 | 7 | 升降塔每 8 趟消耗 1 个，按趟累计余量。 | orbital-mining |
| `base:item_medium_{focus_a,focus_b,focus_c}` | 定向介质 | 6 | 萃取塔每 10 块消耗 1 份，选定成分权重加 5。 | remote-extractor |
| `base:item_fuel_cell` | 航段燃料 | 2 | 远行舱、货运发射台与轨道站的燃料，按航段计。 | region-access |
| `base:item_station_fuel` | 轨道站燃料 | 5 | 轨道站航行用，每航段 ⌈质量 ÷ 20⌉。 | mobile-stations |
| `base:item_gas_canister` | 气源罐装 | 2 | 密封舱气源，也可由当地产出。 | region-environments |
| `base:item_oxidizer` | 氧化剂 | 2 | 补：远行燃料配方的第二成分。 | region-access |
| `base:fluid_crude` | 原油 | 1 | 流体田出产之一，化工起点。 | underground-fluids |
| `base:fluid_gas` | 天然气 | 1 | 流体田出产之一，发电与化工原料。 | underground-fluids |
| `base:fluid_brine` | 卤水 | 1 | 流体田出产之一，提取盐与稀有成分。 | underground-fluids |
| `base:fluid_geothermal` | 地热水 | 2 | 地热田出产，给热工用。 | underground-fluids |
| `base:fluid_noble_{near,far,deep}` | 区域特有流体 | 1 | 近、远、深外域各一种特有流体，经运输送回本土。 | underground-fluids |
| `base:item_resin` | 胶汁 | 0 | 割取胶汁藤所得，聚合物起点。 | biome-catalog |
| `base:item_red_crystal` | 赤晶 | 0 | 开采赤晶簇所得，能级 2 配方需要。 | biome-catalog |
| `base:item_frost_moss` | 霜苔采集物 | 0 | 采集霜苔所得，低温反应原料。 | biome-catalog |
| `base:item_specialty_refined_{1,2,3,4,5,6}` | 特产精炼品 | 3 | 供奉台兑换的各封印区特产精炼品。 | gated-realm |
| `base:item_ruin_scrap_{gear,motor,board}` | 残存设备 | 0 | 旧齿轮、旧电机、旧控制板，损坏状态，只能拆解。 | deep-ruins |
| `base:item_ruin_scrap_{coil,valve,casing}` | 残存设备（补） | 1 | 旧线圈、旧阀、旧机壳，丰富拆解来源。 | deep-ruins |
| `base:item_seed_{resin,frost,crystal}` | 特产种苗 | 1 | 补：胶汁藤、霜苔和晶核的移栽材料。 | biome-catalog |

## 11. 材料

材料与形态沿用 `docs/design/industry-core/materials.md`，这里只登记世界提供的新增材料本体。形态（粉、碎粉、锭、板、杆、线、齿轮、管）由模板展开，不在本表逐一列出。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:mat_silver` | 银 | 2 | 材料表已有，补矿源后可由银矿得到。 | region-ore-tables |
| `base:mat_titanium` | 钛 | 1 | 近外域特产金属。 | region-access |
| `base:mat_tungsten` | 钨 | 2 | 远外域特产金属。 | region-access |
| `base:mat_iridium` | 铱 | 3 | 深外域特产金属。 | region-ore-tables |
| `base:mat_resin` | 胶 | 0 | 由胶汁得到的聚合物基料。 | biome-catalog |
| `base:mat_red_crystal` | 赤晶 | 0 | 晶体类材料，能级 2 配方需要。 | biome-catalog |
| `base:mat_frost_core` | 霜芯 | 0 | 低温反应用的活性材料。 | biome-catalog |
| `base:mat_reef_crystal` | 浮礁晶 | 4 | 浮礁晶簇所得的晶体材料。 | frontier-islands |
| `base:mat_reef_slag` | 浮礁渣 | 4 | 熔渣浮礁所得材料。 | frontier-islands |
| `base:mat_realm_{1,2,3,4,5,6}` | 封印区材料 | 3 | 六种外面没有的材料。 | gated-realm |
| `base:mat_clump_{a,b,c,d}` | 矿团材料 | 3 | 碎石带四类矿团的主产物。 | orbital-mining |
| `base:mat_backfill_binder` | 回填胶结料 | 2 | 补：提高填料强度的辅料，可选。 | excavation-rig |
| `base:mat_shield_lead_alloy` | 屏蔽铅合金 | 1 | 补：屏蔽层与屏蔽部件的基础材料。 | region-environments |
| `base:mat_seal_gasket` | 密封垫 | 2 | 补：密封壳、舱壁的共用耗材。 | region-environments |
| `base:mat_insulating_foam` | 隔热泡沫 | 2 | 补：隔热套与舱壁的材料。 | region-environments |
| `base:mat_thruster_alloy` | 推进合金 | 5 | 补：推进单元的耐热材料。 | mobile-stations |
| `base:mat_gate_lattice` | 门格材料 | 5 | 补：跃迁门框架材料，由外域特产合成。 | gate-network |

## 12. 工具与载具

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:tool_pick_survey` | 勘测镐 | 0 | 补：挖矿体时自动记录知识等级 1 的矿镐，只用本体就能走通首件。 | survey-map |
| `base:vehicle_shuttle` | 往返梭载具 | 5 | 轨道站与地表之间往返。 | mobile-stations |
| `base:vehicle_hopper` | 浮礁载具 | 4 | 浮礁间短程往返。 | frontier-islands |
| `base:vehicle_drone` | 采集无人机 | 7 | 升降塔采集模块派出，按趟计耗，不单独实体化也可。 | orbital-mining |
| `base:vehicle_dolly` | 手推平板车 | 0 | 补：早期搬运矿块的低能级载具。 | excavation-rig |

## 13. 装饰方块

装饰方块按各区域的主题成套提供，每套都有砖、柱、台阶、灯与纹样，纯外观，不进配方。下表按成套登记，每套展开为 4 项。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:deco_ruin_{brick,pillar,slab,lamp}` | 遗迹套 | 0 | 遗迹风格的砖、柱、台阶、灯。 | deep-ruins |
| `base:deco_near_{brick,pillar,slab,lamp}` | 近外域套 | 1 | 近外域风化层衍生的砖、柱、台阶、灯。 | region-environments |
| `base:deco_far_{brick,pillar,slab,lamp}` | 远外域套 | 2 | 熔渣岩衍生的砖、柱、台阶、灯。 | region-environments |
| `base:deco_deep_{brick,pillar,slab,lamp}` | 深外域套 | 3 | 晶化岩衍生的砖、柱、台阶、灯。 | region-environments |
| `base:deco_realm_{brick,pillar,slab,lamp}` | 秘境套 | 3 | 封印区主题的砖、柱、台阶、灯。 | gated-realm |
| `base:deco_reef_{brick,pillar,slab,lamp}` | 浮礁套 | 4 | 浮礁岩衍生的砖、柱、台阶、灯。 | frontier-islands |
| `base:deco_hab_{panel,trim,vent,lamp}` | 舱室套 | 2 | 密封舱内外的面板、饰边、通风口、灯。 | region-environments |
| `base:deco_station_{panel,trim,vent,lamp}` | 轨道站套 | 5 | 站体外观的面板、饰边、通风口、灯。 | mobile-stations |
| `base:deco_gate_{ring,glyph,base,lamp}` | 门套 | 5 | 跃迁门的环、符文、底座、灯。 | gate-network |
| `base:deco_plot_{tile,wall,sign,lamp}` | 地块套 | 1 | 试验地块内的地砖、墙、标牌、灯。 | pocket-plots |
| `base:deco_survey_{marker,flag,sign,post}` | 勘测套 | 0 | 勘测标记旗、牌、桩，供玩家在世界里做记号。 | survey-map |
| `base:deco_banner_{region_a,region_b,region_c}` | 区域旗帜 | 1 | 各区域的旗帜，纯外观。 | region-access |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 1. 地形与基础方块 | 59 |
| 2. 地貌带与特产 | 34 |
| 3. 矿石、矿根与矿床标记 | 55 |
| 4. 采掘与探测设备 | 41 |
| 5. 星球、区域与远行设施 | 41 |
| 6. 防护与环境装备 | 15 |
| 7. 外域设备适配与密封舱 | 19 |
| 8. 秘境、试炼与能量簇 | 25 |
| 9. 试验地块与勘测 | 13 |
| 10. 资源物品 | 62 |
| 11. 材料 | 25 |
| 12. 工具与载具 | 5 |
| 13. 装饰方块 | 47 |
| **合计** | **441** |

按矩阵展开后计数，同一 id 全文只出现一次。其中【已登记】沿用的现有 id 共 34 个。第二轮查漏新增的条目见 [`content-extra.md`](content-extra.md)，合并后总数见下方“补充文件索引”。

## 待补与其他类的交界

- **储运与线缆。** 管道、线缆、抽取与传输节点、储罐、仓库、储物箱归物流与供电类。本清单只登记流体田的“来源”，运输由物流类负责。
- **选矿与材料加工。** 破碎、洗选、尾砂分离、熔炼、材料形态展开由工业核心类登记。本清单的“原矿块”“石粉”只是两边共用的交接物品。
- **发电与能量。** 汲能器作为电源接入电网，电源规则与供电等级在供电类定义。能量簇方块与汲能器登记在本类。
- **化工。** 原油、天然气、卤水等流体的储存与加工归化工类，本类只登记它们作为流体田产物的 id。
- **研究与自动合成。** 勘测进度解锁的图纸、研究项、远行舱配方、轨道站结构图的登记归研究类。
- **防具与武器。** 防护服的通用模型、装备栏位归装备类，本类只登记与环境额度相关的部件。
- **多人与账号。** 队伍图层合并涉及的队伍系统在多人设计里确认。
- **待命名（已给提议）。** 封印区共六区的主题、特产名与精炼品名、矿团四类的具体成分与名称，已在 [`content-proposals.md`](content-proposals.md) 给出提议，待评审。
- **待补（已给提议）。** 区域地貌带 5 × 5 表的其余格位、外域各区流体表、六个封印区的试炼物品清单、遗迹战利品表、供奉台兑换比例，均已在同一文件给出提议，待评审。
- **待核。** 本清单中 `base:` 新 id 需要在落地时对 `blocks.json` 查重，档位以各篇最终确认为准。

## 补充文件索引

本清单已超过单文件 25,000 字节，第二轮查漏后拆为四个文件：

| 文件 | 内容 | 条目数 |
| --- | --- | ---: |
| `content.md`（本文件） | 第 1 至 13 节原清单、有意不做 | 441 |
| [`content-extra.md`](content-extra.md) | 第 14 至 21 节：查漏补充的条目 | 75 |
| [`content-proposals.md`](content-proposals.md) | 封印区、矿团、流体表、气候表、遗迹战利品的提议 | — |
| [`content-loops.md`](content-loops.md) | 玩法循环 43 条，覆盖全部 id | — |

合计 **516** 项（441 + 75），全部按矩阵展开后计。

## 有意不做

下面是参考整合包里与世界、采掘相关、但 mw-game 决定不做的内容类别。理由与设计篇的原则一致：不加生存惩罚、不靠战斗卡进度、规则确定、产出可规划。

| 序号 | 参考中的内容类别 | 不做的理由 | 我们的替代 |
| ---: | --- | --- | --- |
| 1 | 首领战、首领刷怪台与战利品掉落 | 玩家不会因为战斗技能卡在工业进度上，秘境试炼已确认只考生产 | 生产试炼与供奉台 |
| 2 | 进入区域后的失明、冻伤、灼烧等持续负面状态 | 把探索变成忍受，且与“不加生存惩罚”冲突 | 环境额度与自动回舱，不造成伤害 |
| 3 | 遗迹与地牢里的怪物、陷阱、刷怪笼 | 遗迹只是早期捷径，门槛是工具而不是战斗 | 封门按切割工具能级分层 |
| 4 | 死亡后掉落物品、需要找回或靠保险箱保存 | 环境额度归零只返回最近舱室，物品不丢，不需要保险机制 | 回舱信号器与背包原样保留 |
| 5 | 摔落、虚空坠亡、降落伞 | 没有坠落惩罚，也就不需要这类装备 | 浮礁载具与栈桥无坠落惩罚 |
| 6 | 多级拼装火箭、手动驾驶发射、逐级抛掉助推器 | 玩法重心在订单与产线，不在飞行操作 | 远行控制台预览燃料，按航段计费 |
| 7 | 分级氧气罐、手动充气与气泡扩散式供氧管网 | 体积判定的密封舱与额度更简单且可预测 | 舱室气源与防护服额度 |
| 8 | 区域重力、人造重力发生器 | 重力不影响工业规则，增加判定复杂度 | 不做 |
| 9 | 随机天体事件（陨石雨、坠落体）与随机破坏 | 随机破坏会毁掉玩家布局，违背确定性 | 固定生成的矿团与零散矿点 |
| 10 | 随机掉落的小矿 | 产量不可预测，难以规划 | 零散矿点每点固定 1 块 |
| 11 | 靠爆破高产采矿 | 产量无上限，会抢走采掘平台的定位 | 炸药只用来开路和平整地形：方块掉落只留四分之一，机器与容器炸不坏，联机默认只有管理员能点；采矿仍靠采掘平台 |
| 12 | 同一种矿按母岩分别做多个方块版本 | 方块数量膨胀，对玩法无新增信息 | 单一矿方块、条带岩区分深度、露头提示主矿 |
| 13 | 按任意物品反向还原配方的还原台 | 会绕过配方成本和材料链 | 拆解台只限遗迹残存设备，返还一半 |
| 14 | 经验值、经验储存与提取设备 | 项目没有经验系统 | 不做 |
| 15 | 十几颗各有独立生成规则的行星与全套个体化装饰 | 区域按通行等级与环境三项属性区分，足够，且便于维护可达性检查 | 近、远、深外域、浮礁带、碎石带 |
| 16 | 定时重置的资源世界 | 外域本就有永续矿根，重置会破坏基地与在途货物 | 矿根钻机与萃取塔 |
| 17 | 星门虹膜、事件视界伤害与门前防御 | 与“不加惩罚”冲突，多人保护用名单即可 | 门禁面板、只收货开关 |
| 18 | 中立生物、野生驯服与群居动物 | 属于生物类，不在世界与采掘范围 | 交由生物类设计 |
| 19 | 仅用于视觉的大量植物与每种树的整套木制品 | 全量外观成本高，价值有限 | 每个地貌带一种植物与一种树，木板统一 |
| 20 | 日照、昼夜与光照对设备的影响 | 属于供电类 | 太阳能与供电规则归供电类 |

共 20 项。


> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
