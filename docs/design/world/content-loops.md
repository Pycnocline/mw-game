# 世界与采掘类 · 玩法循环

**状态**　提案，待维护者确认。关联任务 #161。本文把 [`content.md`](content.md) 与 [`content-extra.md`](content-extra.md) 登记的全部 id 串成玩家实际会反复做的循环。每条循环一行：循环名、起点、步骤涉及的 id（按先后）、产出与反馈、解锁档位。

约定：

- 步骤里的 id 省略 `base:` 前缀，其余沿用两份清单的写法，花括号为展开写法。每个 id 至少出现在一条循环里；只出现在“造景与标记”一类里的 id 视为**纯装饰**，不进配方。
- “产出/反馈”写玩家能看到的结果：得到什么、界面显示什么。
- “解锁档位”写开始这条循环所需的最低能级，0 至 7。
- 循环之间会衔接，衔接关系写在表后“循环链”。

## 一、勘测与开采

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L01 | 露头找矿 | 出生点附近看到露头 | `outcrop_{iron,copper,coal,tin,zinc,nickel,sulfur,quartz,gold,lead,silver}`、`outcrop_generic` → `tool_pick_survey` → `survey_progress_panel` → `deco_survey_{marker,flag,sign,post}` | 挖到矿体即记知识等级 1，露头变为具体矿种；进度面板显示距下一级图纸还差几处 | 0 |
| L02 | 探测补全图层 | 一级探测器就绪 | `detector_handheld` → `detector_t{1,2,3}` → `survey_table` → `survey_map_item` | 范围内矿床依次升到知识等级 1、2、3，图层自动写入，可在地图上看到剩余块数 | 1 |
| L03 | 图层共享 | 队伍或朋友要对齐图层 | `team_beacon`、`survey_scroll`、`survey_table` | 同队自动合并；跨队用勘测卷按较高等级、较晚读数合并 | 0 |
| L04 | 外域远程勘测 | 想在未加载区域选址 | `remote_survey_array` → `survey_map_item` → `outcrop_{titanium,tungsten,iridium,reef_crystal,reef_slag}` | 阵列覆盖的外域矿床写入图层，为萃取塔与下一级远行舱提供知识等级 | 5 |
| L05 | 流体勘测 | 需要原油、天然气或卤水 | `fluid_probe_t{1,2,3}` → `field_gauge` | 流体田位置、种类、储量比例与初始产率写入图层，读数仪提示还有多少周期降到维持产量 | 1 |
| L06 | 浅层矿根开采首件 | 一级探测器标出主矿与矿根 | `ore_root_{0,1,2,3,4}`、`ore_{iron,copper,coal,tin,zinc}` → `drill_mount` → `drill_power_port` → `drill_t1` → `item_ore_chunk_{iron,copper,coal,tin,zinc}` → `vehicle_dolly` | 矿根每 10 秒出 1 块原矿，手推车运往选矿链，得到第一批金属 | 1 |
| L07 | 矿根升级 | 稳定产出后想提速 | `drill_t{2,3}` → `drill_t{4,5,6}` → `ore_{nickel,sulfur,quartz,gold,lead,silver}` → `item_ore_chunk_{nickel,sulfur,quartz,gold,lead,silver}` → `mat_silver` | 钻机从每 10 秒降到每 2.5 秒一块，规模化的主矿供应 | 2 |
| L08 | 隧道与零散矿点 | 挖隧道或崖壁采石 | `ore_scatter_{home,near,far,deep,belt}`、`stone_banded`、`limestone`、`sandstone`、`basalt`、`permafrost`、`cave_moss`、`glow_mushroom`、`stalactite`、`suit_headlamp` | 每柱每深度带固定数量的痕量矿，同种子位置不变；洞苔与发光菇提供照明 | 0 |
| L09 | 平台逐层采掘与回填 | 中层矿床已勘测到知识等级 3 | `rig_frame` → `rig_t{2,4,6}` → `rig_controller` → `rig_power_port` → `rig_drillfluid_port` → `item_drillfluid` → `rig_output_port` → `rig_backfill_head` → `item_stone_powder` → `item_backfill` → `mat_backfill_binder` → `base:bedrock` | 平台只采矿体，逐层向下；控制器显示当前层与“矿体已清空”；缺回填料时记入待回填清单 | 2 |
| L10 | 流体田抽取 | 流体田已勘测 | `pump_manual` → `pump_pad` → `pump_t{2,3,4,5,6}` → `field_gauge` → `fluid_{crude,gas,brine,geothermal}` | 每 10 秒一个周期产出；产率随储量下降，降到维持产量后不再枯竭；停抽 600 秒恢复 1% | 1 |

## 二、地表采集与基础建造

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L11 | 起步取材与建造 | 新建世界，站在出生点 | `stone`、`dirt`、`grass`、`sand`、`gravel`、`log`、`leaves`、`sapling_{oak,birch,pine,steam}`、`planks`、`glass`、`rock`、`rubble`、`basalt` | 采石、伐木、补种树苗，得到木板与玻璃，搭起第一座工棚；木材可再生 | 0 |
| L12 | 取水与洗选 | 河岸或湿地有水 | `water`、`reed`、`flora_water_{lily,weed}`、`silt`、`clay`、`ice`、`snow`、`red_sand` | 水源与芦苇指示河道；淤泥洗得细砂，黏土烧砖，冰融得水 | 0 |
| L13 | 地貌带特产采集 | 认出地貌带 | `biome_surface_{highland,riverbank,wetland,gravel_flat,snow_ridge,dry_steppe,boreal}`、`topsoil_loam`、`log_{birch,pine,steam}`、`leaves_{birch,pine,steam}`、`shrub`、`flora_{meadow,heath,marsh,dune,frost,steam}`、`specialty_{red_crystal,resin_vine,frost_moss}`、`item_{red_crystal,resin,frost_moss}`、`mat_{resin,red_crystal,frost_core}` | 割取胶汁、开采赤晶、采集霜苔，得到能级 2 配方需要的特产材料 | 0 |
| L14 | 特产移栽与晶核再生 | 想长期供应植物或晶簇特产 | `crystal_seed`、`planter_bed`、`item_seed_{resin,frost,crystal}`、`topsoil_loam` | 植物特产在移栽床里持续产出；晶簇靠晶核再生，不需要每次跑远 | 1 |
| L15 | 保底检查回访 | 新建世界或换出生点 | `biome_surface_*` 与上表中的特产，由 `biome-catalog.md` 的保底步骤保证 | 出生点 1,024 格内总有能级 2 以下配方所需的特产来源 | 0 |

## 三、遗迹与秘境

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L16 | 遗迹探索 | 看见塔基残标或遗迹罗盘指向 | `ruin_compass` → `ruin_marker` → `ruin_stair` → `ruin_door_t{1,2,3}`（配合 `cut_tool_t{1,2,3}`）→ `ruin_chest` → `item_ruin_scrap_{gear,motor,board,coil,valve,casing}` → `ruin_archive`、`ruin_archive_far`、`ruin_archive_deep` | 每层内容由种子与坐标决定；档案在图层标出矿床；没有怪物，门槛是切割工具能级 | 0 |
| L17 | 遗迹拆解 | 背包里有残存设备 | `ruin_dismantler` → `rubble` | 拆回配方材料的一半，按微份计，补足首批设备缺的少量铜线与钢 | 0 |
| L18 | 遗迹建材与外观 | 想用遗迹风格建造 | `ruin_brick`、`ruin_brick_cracked`、`ruin_floor`、`ruin_pillar`、`moss_stone`、`deco_ruin_{brick,pillar,slab,lamp}` | 纯装饰，遗迹砖不进配方，用来搭展示或仓库外观 | 0 |
| L19 | 秘境试炼 | 能级 3 材料备齐 | `realm_activator` → `realm_gate_frame` → `realm_gate_core` → `realm_beacon` → `realm_map` → `realm_ground_{1,2,3,4,5,6}` → `realm_seal_stone` → `realm_seal_aura` → `trial_altar_{1,2,3,4,5,6}` → `trial_input_port` → `trial_progress_panel` → `trial_record_panel` → `realm_trophy_{1,2,3,4,5,6}` | 任意连续 300 秒交付规定数量即解封；面板显示窗口内累计与还差多少，纪录面板记最高值 | 3 |
| L20 | 封印区产区开发 | 某区已解封 | `specialty_realm_{1,2,3,4,5,6}` → `item_specialty_realm_{1,2,3,4,5,6}` → `ore_realm_{1,2,3,4,5,6}` → `item_ore_chunk_realm_{1,2,3,4,5,6}` → `mat_realm_{1,2,3,4,5,6}` → `drill_t{3,4}` | 封印区特产与矿用矿根钻机持续产出，得到外面没有的材料 | 3 |
| L21 | 供奉兑换 | 本土产线稳定，但封印区远 | `offering_altar_{1,2,3,4,5,6}` → `item_specialty_refined_{1,2,3,4,5,6}` | 交付规定数量换一份特产精炼品，无需亲自到当地 | 3 |
| L22 | 秘境造景 | 想纪念解封 | `deco_realm_{brick,pillar,slab,lamp}` | 纯装饰 | 3 |

## 四、远行、防护与货运

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L23 | 远行舱制造 | 勘测进度达标，图纸已解锁 | `capsule_hull_t{2,3,4}` → `capsule_core_t{2,3,4}` → `capsule_tank_t{2,3,4}` → `capsule_cargo_t{2,3,4}` → `capsule_t{2,3,4}` → `launch_pad_t{2,3,4}` → `mat_{titanium,tungsten,iridium}` → `ore_{titanium,tungsten,iridium}` → `item_ore_chunk_{titanium,tungsten,iridium}` | 远行舱的一项材料只产自低一级的外域，形成“去近处取材、再去远处”的链条 | 2 |
| L24 | 出发与补给 | 舱已造好 | `capsule_console` → `item_fuel_cell` → `item_oxidizer` → `beacon` → `landing_default` → `capsule_t{2,3,4}` | 出发前显示往返燃料；燃料不够返程时明确提示需在当地补给；首次落在默认着陆点，之后可选自建信标 | 2 |
| L25 | 防护与环境额度 | 到达外域户外 | `suit_core`、`suit_insulation`、`suit_seal`、`suit_shield_t{1,2,3}`、`suit_helmet`、`suit_gauge`、`suit_recharge_pack`、`env_scanner`、`capsule_homing`、`mat_shield_lead_alloy` | 额度上限 600，户外每秒消耗，进舱每秒恢复 20；降到 0 自动回最近舱室，背包保留，无死亡掉落 | 2 |
| L26 | 外域建站与密封 | 到了需要长期作业的外域 | `hab_core`、`hab_wall`、`hab_window`、`hab_airlock`、`hab_door_big`、`hab_pressure_port`、`hab_light`、`hab_seal_check`、`hab_gas_supply`、`hab_gas_tank`、`item_gas_canister`、`hab_gas_separator_t{3,4,5}`、`mat_seal_gasket`、`mat_insulating_foam` | 舱内每分钟每 100 格体积耗 1 份气源；舱壁被拆立即显示失密封位置，恢复后自动重新密封 | 2 |
| L27 | 设备适配 | 外域设备放不了 | `adapter_slot`、`adapter_insulation`、`adapter_sealed`、`adapter_shield_t{1,2,3}` | 界面列出缺哪一项、差几级；装回适配件后已开工的批次继续，不丢进度 | 1 |
| L28 | 外域地表与特产 | 首次抵达某个外域 | `regolith_t{1,2,3}`、`slag_rock`、`slag_pool`、`glassy_rock`、`vacuum_dust`、`region_surface_{near_spore,near_rime,far_ash,far_slag,deep_glow}`、`specialty_near_{spore_bloom,rime_flower}`、`specialty_far_{ash_cap,slag_bloom}`、`specialty_deep_glow_lichen`、`item_specialty_{near_spore,near_rime,far_ash,far_slag,deep_glow}`、`ore_root_{5,6,7,8,9,10,11}`、`fluid_noble_{near,far,deep}` | 外域各有通用金属可就地造钻机，也有只此一处的特产与特有流体 | 1 |
| L29 | 货运回流 | 外域采掘点开始稳定产出 | `cargo_launcher` → `cargo_fuel_port` → `cargo_pod` → `cargo_queue_panel` → `cargo_receiver` | 每 600 秒发一舱，舱容 400 份，订单显示每批货的在途与预计到达时刻；仓满则停靠等待 | 4 |
| L30 | 外域探索与短程搬运 | 需要在外域跑图或搬货 | `vehicle_rover_t{2,3}`、`vehicle_dolly`、`hab_door_big` | 探索车自带小型货箱，可开进密封舱，不增加额外后果 | 0 |
| L31 | 外域造景 | 想让基地有区域特色 | `deco_{near,far,deep}_{brick,pillar,slab,lamp}`、`deco_hab_{panel,trim,vent,lamp}`、`deco_banner_{region_a,region_b,region_c}` | 纯装饰 | 1 |

## 五、浮礁、碎石带与大型设施

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L32 | 浮礁勘察与搭桥 | 抵达浮礁带 | `reef_crystal_rock`、`reef_slag_rock`、`reef_tundra_soil`、`reef_bridge_plank`、`reef_lantern`、`reef_anchor`、`vehicle_hopper`、`reef_hopper` | 灯标出边界与可搭桥点；短程载具无坠落惩罚，无敌对生物 | 4 |
| L33 | 能量簇供电 | 浮礁采掘点缺电 | `handheld_tap` → `energy_cluster_{crystal,slag,tundra}` → `energy_cluster_tap_t{4,5,6}` → `energy_cluster_gauge` | 先用手持汲能器给小设备临时供电；设 p = r 后长期无燃料供电；读数仪给出何时降到恢复速率 | 3 |
| L34 | 浮礁特产开采 | 浮礁采掘点就绪 | `specialty_reef_{crystal,slag,tundra}`、`item_specialty_{reef_crystal,reef_slag,reef_tundra}`、`ore_reef_{crystal,slag}`、`item_ore_chunk_{reef_crystal,reef_slag}`、`mat_{reef_crystal,reef_slag}`、`deco_reef_{brick,pillar,slab,lamp}` | 浮礁特产与矿持续产出；浮礁岩可作建材 | 4 |
| L35 | 碎石带采矿 | 抵达无地面区域 | `clump_rock`、`clump_crust`、`ore_clump_{a,b,c,d}` → `rig_t{4,6}` → `item_ore_chunk_clump_{a,b,c,d}` → `mat_clump_{a,b,c,d}` | 矿团无矿根，必须用采掘平台；矿团类型由矿床表决定 | 4 |
| L36 | 轨道升降塔采集 | 能级 7，需要大宗矿团 | `lift_core` → `lift_shaft` → `lift_module_slot` → `lift_collector` → `lift_distance_panel` → `lift_power_port` → `item_drill_bit` → `vehicle_drone` → `lift_output_port` | 设定作业距离 1 至 100，面板直接列出候选类型、每轮比例与成分；每趟往返 2d + 20 秒，带回 64 块 | 7 |
| L37 | 萃取塔远程产出 | 外域矿床勘测到知识等级 2 | `extractor_controller` → `extractor_casing_t{6,7}` → `extractor_power_port` → `extractor_medium_port` → `item_medium_{focus_a,focus_b,focus_c}` → `extractor_status_panel` → `extractor_io` | 只计入完整成分的矿床；能级 6 每 2 秒、能级 7 每 1 秒产出 1 块；介质每 10 块耗 1 份并提高指定成分权重 | 6 |
| L38 | 轨道站建造与航行 | 想把生产搬到轨道上 | `station_core`、`station_hull`、`station_window`、`station_thruster_t{5,6,7}`、`mat_thruster_alloy`、`station_fuel_tank`、`item_station_fuel`、`station_nav_console`、`station_thrust_gauge`、`station_permission_panel` | 总推力不低于质量的 1/50 才能起航，读数提示还差多少；航行中货物计在途 | 5 |
| L39 | 站内对接与地表往返 | 轨道站就位 | `station_dock`、`station_shuttle`、`vehicle_shuttle`、`deco_station_{panel,trim,vent,lamp}` | 货舱对接站点，往返梭单程燃料 20，轨道站成为燃料中转点 | 5 |
| L40 | 跃迁门往返与大流量 | 两端都已亲自抵达并建好门 | `gate_frame_t5`、`mat_gate_lattice`、`gate_controller`、`gate_dial_pad`、`gate_address_book`、`gate_power_port`、`gate_cargo_port`、`gate_pass_zone`、`gate_receive_only_switch`、`gate_access_panel`、`deco_gate_{ring,glyph,base,lamp}` | 拨号 5 秒，每秒预留 10 单位，物流每秒最多 20 份并原子结算；未知地址不扣能量 | 5 |

## 六、试验地块与蓝图

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L41 | 地块试验 | 想先测一套产线 | `plot_door` → `plot_locker` → `plot_layer_{stone,dirt,sand,water}`、`plot_floor`、`plot_boundary`、`void_fill` → `plot_virtual_bin`、`plot_virtual_power` → `plot_report_panel` → `plot_exit_filter` → `plot_reset_switch` | 进入前寄存真实物品，领取虚拟料箱，订单面板给出首批交付、整单交付、峰值功率与总能耗；离开时提示移除了什么 | 1 |
| L42 | 蓝图落地 | 地块里的布局满意 | `blueprint_table` → `blueprint` | 导出布局，在主世界按真实材料建造 | 1 |
| L43 | 地块造景 | 想让地块像基地 | `deco_plot_{tile,wall,sign,lamp}` | 纯装饰 | 1 |

## 循环链

玩家的大致走法是把上面的循环接成四条主线：

1. **起点线**：L01 → L06 → L11 → L12 → L13 → L16，得到第一批材料与设备。
2. **扩产线**：L02 → L05 → L07 → L09 → L10 → L14，探测、开采、选矿、供应形成稳定产线。
3. **远行线**：L23 → L24 → L25 → L26 → L27 → L28 → L29，外域材料回流本土，补出下一级远行舱。
4. **规模线**：L35 → L36 → L37 → L38 → L40，碎石带、萃取塔、轨道站与跃迁门接管大宗供应。

秘境（L19 至 L21）与浮礁（L32 至 L34）是两条独立的支线，各自有解锁条件，不阻塞主线。试验地块（L41、L42）随时可用，不改变进度。
