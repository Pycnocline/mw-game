# 工业核心：各座工厂的专用条目

[详细内容清单](content.md) 的分册，约定同那一篇。按厂分节，每座厂一节。厂房怎么围合、什么条件开工见 [电路篇](circuits.md) 第 2 节。数值都是暂定。

## 17 电池厂

信息时代的厂。进料是镍粉、锂盐、石墨粉、铝板、铜板、隔膜、钢板和石脑油，出二级电池组，八个电池组装一个二级储能柜。锂盐由黏土离心分出；石墨粉用焦炭粉碎，或用煤粉慢做；隔膜用塑料板，或用布慢做。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_battery | 电池厂房终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:battery_mixer_t5 | 搅拌釜 | t5 | 厂房内工位，镍粉、锂盐和石墨粉搅成电极浆料 | circuits |
| base:battery_coater_t5 | 涂布头 | t5 | 厂房内工位，浆料涂上铝箔铜箔成湿极卷 | circuits |
| base:battery_dryer_t5 | 烘干段 | t5 | 厂房内工位，把湿极卷烘干成极卷 | circuits |
| base:battery_calender_t5 | 辊压机 | t5 | 厂房内设备，把极卷压实 | circuits |
| base:battery_slitter_t5 | 分切机 | t5 | 厂房内设备，宽极卷切成窄极片 | circuits |
| base:battery_winder_t5 | 卷绕机 | t5 | 厂房内设备，极片夹隔膜卷成卷芯 | circuits |
| base:battery_filler_t5 | 注液机 | t5 | 厂房内设备，卷芯装壳注入电解液 | circuits |
| base:battery_formation_t5 | 化成架 | t5 | 厂房内设备，成批充放电分容 | circuits |
| base:battery_packer_t5 | 成组线 | t5 | 厂房内设备，八只电芯装成一个电池组 | circuits |
| base:lithium_salt | 锂盐 | — | 黏土里分出的锂料，配正极和电解液 | circuits |
| base:graphite_powder | 石墨粉 | — | 焦炭或煤粉做的负极料 | circuits |
| base:separator_film | 隔膜 | — | 塑料板或布做的电芯隔层 | circuits |
| base:electrode_slurry | 电极浆料 | — | 涂布用的浆料 | circuits |
| base:wet_coil | 湿极卷 | — | 刚涂上浆料、还没烘干的宽极卷 | circuits |
| base:electrode_coil | 涂布极卷 | — | 涂好烘干的宽极卷 | circuits |
| base:pressed_coil | 辊压极卷 | — | 压实后的极卷 | circuits |
| base:electrode_strip | 极片 | — | 分切好的窄极片 | circuits |
| base:cell_core | 卷芯 | — | 极片和隔膜卷成的芯 | circuits |
| base:green_cell | 待化成电芯 | — | 注好液、还没充过电的电芯 | circuits |
| base:battery_cell | 动力电芯 | — | 化成分容合格的电芯 | circuits |

## 18 汽车厂

电气时代的厂。钢板冲压、焊接、喷漆、烘干成车身段；发动机、车轮和载具核心各有一条分装线，也可以把手工做的直接送进厂；三条总装线分别下线小车、卡车和工程车。总装的用料从 `mw-vehicle-plan` 的图纸现算：木板、铁块、铜块每 8 格合一段车身（零头进一），玻璃、发动机、车轮和核心照图纸的件数，所以图纸改了这里自动跟着变。橡胶板和白涂料由炼化厂支线大量供应，也可以用树脂加煤粉、树脂加白染料慢做；一级电池组用铅板和铜板做，或由一个二级电池组拆成四个。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_car | 汽车厂房终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:car_press_t4 | 冲压工位 | t4 | 冲压线的一个工位，大压机把钢板压成车身冲压件 | circuits |
| base:car_welder_t4 | 焊装工位 | t4 | 焊装线的一个工位，机器人把冲压件焊成白车身段 | circuits |
| base:car_sprayer_t4 | 喷涂工位 | t4 | 喷涂室的一段，给白车身段喷漆 | circuits |
| base:car_oven_t4 | 烘干段 | t4 | 烘干炉的一段，成批烘干漆面 | circuits |
| base:car_engine_line_t4 | 动力装配工位 | t4 | 动力分装线的一个工位，钢板、铜板和黄铜齿轮装成发动机 | circuits |
| base:car_tyre_press_t4 | 车轮硫化工位 | t4 | 车轮分装线的一个工位，橡胶板和钢板压成车轮 | circuits |
| base:car_dash_line_t4 | 驾驶舱工位 | t4 | 驾驶舱分装线的一个工位，控制板、电池组和塑料板装成载具核心 | circuits |
| base:car_final_t4 | 小车总装工位 | t4 | 小车总装线的一个工位，总装并下线整车小车 | circuits |
| base:truck_final_t4 | 卡车总装工位 | t4 | 卡车总装线的一个工位，总装并下线整车卡车 | circuits |
| base:digger_final_t4 | 工程车总装工位 | t4 | 工程车总装线的一个工位，总装并下线整车工程车 | circuits |
| base:body_panel | 车身冲压件 | — | 钢板压出的车身板件 | circuits |
| base:body_frame | 白车身段 | — | 焊好、还没上漆的一段车身 | circuits |
| base:body_wet | 湿漆车身段 | — | 刚喷好漆、等着烘干的一段车身 | circuits |
| base:body_painted | 漆面车身段 | — | 烘干好、可以总装的一段车身 | circuits |

## 19 设备配套组件

厂房里的大设备由几种独立方块挨着拼成，没有哪一块代表整台。干活的是工位，摆几个就有几倍产量；配套各厂共用，每台最多带四个工位，挨着的两组自动并成一组。缺配套的工位停着，页面说清缺哪样。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_control | 控制柜 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_power | 配电柜 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_loader | 上下料台 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_furnace | 加热炉 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_cooler | 冷凝器 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |
| base:plant_pump | 泵组 | — | 设备的配套组件，挨着工位放，每台带四个工位 | circuits |

## 20 大型钢铁厂的中间料

大型钢铁厂的设备拆成十种组件，一件一道工序，由中间料串起来。混合铁水、粗钢水和荒煤气是流体，只在厂里流转；下面两样是物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:furnace_burden | 高炉炉料 | — | 按比例配好的矿和焦，从高炉顶上加进去 | circuits |
| base:hot_slab | 红热板坯 | — | 连铸机拉出来、还没切断的板坯 | circuits |

## 21 铝厂

电气时代的厂。铝土矿加碱块和水溶出、分解、焙烧成氧化铝，电解成铝水，连续铸成铝锭，再轧成铝板、挤成铝杆。阳极用焦炭。电解是最费电的一段。碱块由装配机拿石灰石和木炭烧制。焦炭主要来自钢铁厂焦炉，也能用装配机拿煤慢慢焖。中间产物都留在厂里，出厂的是铝板和铝杆。电解车间要排风。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_alum | 铝厂房终端 | — | 围合厂房的终端，排风够了就开工 | circuits |
| base:alum_digester_t4 | 溶出槽 | t4 | 厂房内设备，铝土矿加碱块和水溶出铝酸钠浆 | circuits |
| base:alum_precipitator_t4 | 分解槽 | t4 | 厂房内设备，铝酸钠浆分解出氢氧化铝 | circuits |
| base:alum_calciner_t4 | 焙烧窑 | t4 | 厂房内设备，氢氧化铝焙烧成氧化铝 | circuits |
| base:alum_cell_t4 | 铝电解槽 | t4 | 厂房内设备，氧化铝用焦炭做阳极电解出铝水 | circuits |
| base:alum_caster_t4 | 铝铸锭机 | t4 | 厂房内设备，铝水连续铸成铝锭 | circuits |
| base:alum_mill_t4 | 铝轧机 | t4 | 厂房内设备，铝锭轧成铝板 | circuits |
| base:alum_press_t4 | 铝挤压机 | t4 | 厂房内设备，铝锭挤成铝杆 | circuits |
| base:lye | 碱块 | — | 石灰石和木炭烧制的强碱块，溶出铝土矿用 | circuits |
| base:alum_liquor | 铝酸钠浆 | — | 铝土矿溶进碱液后的浆料 | circuits |
| base:alum_hydroxide | 氢氧化铝 | — | 分解槽里析出的白色沉淀 | circuits |
| base:alumina | 氧化铝 | — | 送进电解槽的白色粉料 | circuits |

## 22 玻璃厂

细沙、纯碱和石灰岩烧成玻璃。纯碱是厂里用石灰岩和煤慢慢烧的。车间级只有纯碱窑和小熔窑；厂房级是一条浮法线：配料、熔化、锡槽、退火、切割、钢化，另有研磨机出基板玻璃。钢化出的就是汽车厂和建筑用的玻璃。长设备按段拼装，同一段多放几台就多几份产能；每段要挨着配套组件（见上一节）才开工。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_glass | 玻璃厂房终端 | — | 围合厂房的终端，排风达标就开工 | circuits |
| base:glass_soda_kiln_t3 | 纯碱窑 | t3 | 厂房内设备，石灰岩和煤慢慢烧成纯碱 | circuits |
| base:glass_pot_kiln_t3 | 小熔窑 | t3 | 厂房内设备，车间级熔窑，细沙加纯碱直接出玻璃块 | circuits |
| base:glass_batcher_t4 | 配料塔 | t4 | 厂房内设备，细沙、纯碱和石灰岩配成料 | circuits |
| base:glass_melter_t4 | 熔窑熔化段 | t4 | 厂房内设备，配合料烧成玻璃液料团 | circuits |
| base:glass_float_bath_t4 | 锡槽段 | t4 | 厂房内设备，料团在锡面上摊平成玻璃带 | circuits |
| base:glass_lehr_t4 | 退火窑段 | t4 | 厂房内设备，玻璃带缓慢降温成原片 | circuits |
| base:glass_cutter_t4 | 切割机 | t4 | 厂房内设备，原片裁成料片 | circuits |
| base:glass_temperer_t4 | 钢化炉 | t4 | 厂房内设备，料片加热急冷成能用的玻璃 | circuits |
| base:glass_polisher_t4 | 研磨机 | t4 | 厂房内设备，原片研磨成基板玻璃 | circuits |
| base:soda_ash | 纯碱 | — | 石灰岩烧出的助熔料 | circuits |
| base:glass_batch | 玻璃配合料 | — | 配好、等着进熔窑的料 | circuits |
| base:glass_gob | 玻璃料团 | — | 熔好的玻璃料 | circuits |
| base:glass_ribbon | 浮法玻璃带 | — | 锡槽里摊平的玻璃 | circuits |
| base:glass_sheet | 玻璃原片 | — | 退火好的大片玻璃 | circuits |
| base:glass_blank | 玻璃料片 | — | 裁好、还没钢化的玻璃 | circuits |
| base:substrate_glass | 基板玻璃 | — | 磨得极平的薄玻璃 | circuits |

## 24 造船厂

电气时代的厂。钢板切割、分段焊接、涂装，再吊进船坞合拢成整条船体，最后在舾装码头装机下线。合拢和舾装的用料从 `mw-vehicle-plan` 的船图纸现算：结构方块每 8 格合一个涂装分段（零头进一），发动机、螺旋桨、舵和核心照图纸件数。发动机和核心由汽车厂供应，也可以用手工做的。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_ship | 造船厂终端 | — | 围合厂房的终端，排风达标就开工 | circuits |
| base:ship_cutter_t4 | 钢板切割工位 | t4 | 切割线的一个工位，割炬把钢板切成船体板 | circuits |
| base:ship_welder_t4 | 分段焊接工位 | t4 | 分段焊接线的一个工位，把船体板焊成船体分段 | circuits |
| base:ship_sprayer_t4 | 分段涂装房 | t4 | 涂装线的一间，给船体分段喷漆并烘干 | circuits |
| base:ship_screw_t4 | 螺旋桨加工工位 | t4 | 铜板铸成并磨好螺旋桨 | circuits |
| base:ship_rudder_t4 | 舵叶工位 | t4 | 钢板焊成舵叶 | circuits |
| base:ship_dock_t4 | 船坞合拢工位 | t4 | 干船坞的一段，龙门吊把分段吊到龙骨墩上合拢成船体 | circuits |
| base:ship_outfit_t4 | 舾装工位 | t4 | 舾装码头的一段，装上发动机、螺旋桨、舵和核心，下线整船 | circuits |
| base:hull_plate | 船体板 | — | 切好形状的厚钢板 | circuits |
| base:hull_block | 船体分段 | — | 焊好、还没涂装的一段船体 | circuits |
| base:hull_painted | 涂装分段 | — | 喷好漆、可以吊进船坞的一段船体 | circuits |
| base:hull_joined | 合拢船体 | — | 坞内合拢好、等着舾装的整条船体 | circuits |

## 25 配套港口

电气时代的长途货运。水边摆调度台和岸桥，隔海再摆一套，两座调度台设成同一个航线号就通航，一艘货船来回跑。管道把货送进调度台、从对岸的调度台取走；岸桥一箱 64 件，台数越多装卸越快。站在码头上面朝水面放岸桥，大梁就伸到水上；船靠在大梁下面，从脚下往外第 28 格附近要有水。货船按航线转弯开，单机和联机画的是同一条路。样板在 `tools/gen_campus_port.py`。规则归 `mw-sea-lane`，认方块和配对归 `mw-mod-seaport`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:dock_office_t4 | 港口调度台 | t4 | 管一个泊位：设航线号，收发货物，指挥附近的岸桥 | circuits |
| base:quay_crane_t4 | 岸桥 | t4 | 架在码头边，一箱一箱装船卸船；一个泊位可以多摆几台 | circuits |

## 26 电路板与贴片厂

电气时代的厂。铜箔和树脂板进，控制板和主板出；铜箔正路来自铜厂，压延机是慢速替代。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_pcb | 电路板厂终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:pcb_foil_mill_t4 | 铜箔压延机 | t4 | 厂房内设备，铜板慢慢压成铜箔，没有铜厂时用 | circuits |
| base:pcb_press_t4 | 层压机 | t4 | 厂房内设备，铜箔和树脂板热压成覆铜基板 | circuits |
| base:pcb_drill_t4 | 数控钻床 | t4 | 厂房内设备，给基板成排钻孔 | circuits |
| base:pcb_etcher_t4 | 蚀刻线 | t4 | 厂房内设备，硫液蚀掉多余的铜，留下线路 | circuits |
| base:pcb_printer_t4 | 丝印机 | t4 | 厂房内设备，刷上阻焊层 | circuits |
| base:pcb_mounter_t4 | 贴片机 | t4 | 厂房内设备，把元件贴到板上 | circuits |
| base:pcb_reflow_t4 | 回流焊炉 | t4 | 厂房内设备，过炉熔锡焊牢 | circuits |
| base:pcb_tester_t4 | 光学检测台 | t4 | 厂房内设备，检测合格后出控制板 | circuits |
| base:pcb_mounter_t5 | 芯片贴装机 | t5 | 厂房内设备，焊好的板翻面贴上成品芯片 | circuits |
| base:pcb_tester_t5 | 飞针测试台 | t5 | 厂房内设备，通电测试后出主板 | circuits |
| base:pcb_laminate | 覆铜基板 | — | 压合好、还没加工的板 | circuits |
| base:pcb_drilled | 钻孔基板 | — | 钻好孔的基板 | circuits |
| base:pcb_etched | 蚀刻线路板 | — | 蚀出线路的裸板 | circuits |
| base:pcb_masked | 阻焊线路板 | — | 刷好阻焊层、等着贴片 | circuits |
| base:pcb_mounted | 贴片线路板 | — | 元件贴好、等着过炉 | circuits |
| base:pcb_soldered | 焊接线路板 | — | 过完炉的单面板 | circuits |
| base:pcb_chipped | 芯片主板半成品 | — | 背面贴好芯片、等着测试 | circuits |

## 27 净水厂

信息时代的配套厂。半导体厂的清洗台每洗一批出 200 毫升废水：厂里没有接收它的出料口时直接排走，不耽误清洗；接了出料口就能收集起来送到净水厂。废水先沉淀，再曝气，最后过滤成可以回用的蒸馏水，沿途的污泥压成泥饼，送进大型焚烧炉发电。惰性废液走蒸发器，同样收回蒸馏水。样板在 `tools/gen_campus_water.py`，小车间和大厂房各有一张图纸。数值都是暂定。

设备和污泥登记在 `crates/mw-content/src/waterworks_items.rs`，三种水登记在流体表：

- 净水厂房终端（`plant_terminal_water`）：围合厂房的终端，排风达标就开工。
- 沉淀池（`water_settler_t4`）：圆形沉淀池，刮泥桥慢慢转，把废水里的泥沉到池底。
- 曝气池（`water_aerator_t4`）：曝气池，鼓风打碎水面，分解溶在水里的脏东西。
- 过滤罐组（`water_filter_t4`）：装焦炭的过滤罐，把处理水滤成蒸馏水。
- 污泥压滤机（`water_press_t4`）：把污泥压干成泥饼。
- 废液蒸发塔（`water_evaporator_t4`）：把惰性废液蒸干，收回蒸馏水，剩下污泥。
- 废水（`waste_water`）：清洗台用过的脏水。
- 上清水（`settled_water`）：沉淀过、还要曝气的水。
- 处理水（`treated_water`）：曝气过、还要过滤的水。
- 污泥（`water_sludge`）：沉淀和曝气留下的湿泥。
- 泥饼（`sludge_cake`）：压干的污泥，焚烧炉的燃料，热值 200/份。

## 28 光伏厂

信息时代起的能源厂，把沙做成光伏板。沙和焦炭铸成多晶硅锭，线切成片，扩散出结，印上银电极，再和玻璃、铝板层压成一级光伏板。六档多一道镀减反膜，栅线更细，用两层玻璃压成三级光伏板。铸锭比拉单晶粗，一炉出得多，片子便宜，但不能代替晶圆厂要的单晶。厂房要洁净度 60 和排风。样板在 `tools/gen_campus_solar.py`，小车间和大厂房各有一张图纸，厂房屋顶和地面电站铺着真的光伏板，电存进电池方阵。数值都是暂定。

设备和中间料登记在 `crates/mw-content/src/photovoltaic_items.rs`：

- 光伏厂终端（`plant_terminal_solar`）：围合厂房的终端，洁净度和排风达标就开工。
- 硅料铸锭炉（`pv_caster_t5`）：把沙和焦炭熔铸成多晶硅锭。
- 硅片线切机（`pv_saw_t5`）：一根硅锭切成 36 片太阳能晶片。
- 扩散炉管组（`pv_diffuser_t5`）：通氧加热，做出发电的结。
- 电极丝印机（`pv_printer_t5`）：印上银电极，得到光伏电池片。
- 组件层压机（`pv_laminator_t5`）：电池片夹进玻璃和铝板，压成一级光伏板。
- 减反膜镀膜机（`pv_coater_t6`）：通氢镀一层减反膜。
- 细栅丝印机（`pv_printer_t6`）：印更细的栅线，得到高效电池片。
- 双玻层压机（`pv_laminator_t6`）：两层玻璃夹住高效电池片，压成三级光伏板。
- 多晶硅锭（`silicon_brick`）：铸锭炉的产物，切片用。
- 扩散硅片（`pv_junction`）：做好结、还没有电极的片子，两条线共用。
- 光伏电池片（`pv_cell`）：常规线的电池片。
- 镀膜硅片（`pv_junction_coated`）：镀过减反膜的扩散硅片。
- 高效电池片（`pv_cell_fine`）：高效线的电池片。
