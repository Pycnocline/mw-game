# 生物 · 玩法循环

**状态**　提案，待维护者确认。关联任务 #162，是 [`content.md`](content.md) 的“玩法循环”一节正文，与 [`content-supplement.md`](content-supplement.md) 的新增条目配套。本篇把农业生物类的每一个条目挂到至少一条循环上：循环名｜起点｜步骤涉及的 id｜产出与反馈｜解锁档位。

## 书写约定

- id 可用花括号缩写，例如 `base:crop_{wheat,rye}` 代表 `base:crop_wheat` 与 `base:crop_rye`。`<键>` 表示整族。
- 菜品按模板成组：`base:dish_stew_*` 代表“炖”模板下全部已登记菜品，其余模板同理。
- 档位写最早可开始该循环的能级，与 [决策 0004](../../decisions/0004-progression.md) 的能级一致；范围写作“起点至满配”。
- 规则数据项（预设、增益、图鉴）作为循环的反馈出现。
- 已登记的通用 id（`base:log`、`base:leaves`、`base:planks`、`base:water`、`base:dirt`、`base:grass`、`base:chest`、`base:tank`、`base:glass`、`base:ore_<金属>`）出现在循环中只作引用。

## A. 采集与早期材料

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| A1 野外首餐 | 开局在起始区域遇到浆果丛 | `base:wild_berry_bush`、`base:wild_fruit_tree`、`base:wild_fruit`、`base:produce_berry`、`base:preset_diet_relaxed` | 采到浆果与野果即可吃；浆果丛 10 分钟后再长，鼓励回访；轻松预设下没有饱腹压力 | 0 |
| A2 纤维到绳 | 野外纤维草 | `base:wild_fiber_grass`、`base:tool_sickle`、`base:fiber`、`base:seed_fiber`、`base:rope` | 3 份纤维编成 1 份绳，开出第一台过滤装置与绑扎工具；偶得种子，转入 C1 | 0 |
| A3 树脂到胶 | 暖至炽湿润区的树脂藤 | `base:specialty_resin_vine`、`base:tool_scraper`、`base:resin`、`base:glue`、`base:sapling_resin`、`base:log_resin`、`base:planks_resin` | 刮刀取树脂，熔炉熬成胶，成为控制板的可选原料；也可种树脂树取木材与树脂 | 0 |
| A4 霜苔采集 | 寒至凉带的霜苔 | `base:specialty_frost_moss`、`base:tool_sickle` | 采得霜苔束，作保温填料与发酵辅料；是寒带起始区域的早期来源 | 0 |
| A5 移栽带回 | 野外遇到可采植物 | `base:tool_transplant_spade`、`base:wild_berry_bush`、`base:wild_fiber_grass`、`base:wild_herb_patch`、`base:wild_mushroom_patch`、`base:wild_garden`、`base:seed_bag_wild`、`base:seed_{berry,fiber,herb,shroom}` | 把野生植物变成基地里的种子袋，三项性状 2/2/2，进入作物杂交体系（C3） | 0 |
| A6 野生菜园开袋 | 野生菜园 | `base:wild_garden`、`base:seed_bag_wild`、`base:seed_{wheat,rye,rice,maize,carrot,cabbage,potato,bean,pumpkin,tomato,chili,melon,berry,barley,leek,beet,cotton,sunseed}` | 每包按区域作物表等权抽取一种作物，开袋有惊喜；是各区域作物差异的体现 | 0 |
| A7 蜂巢取蜂 | 野外蜂巢 | `base:wild_hive`、`base:tool_hive_scoop`、`base:bee_princess`、`base:bee_drone` | 取得母蜂与雄蜂，蜂巢 15 分钟后可再取；进入 D1 | 0 |
| A8 汁嘴取汁 | 凉至温区的野生糖枫 | `base:wild_maple`、`base:sap_tap`、`base:fluid_maple_sap`、`base:syrup_maple` | 野外第一次拿到甜味来源；转入 F1 | 0 |
| A9 大树砍伐 | 寒至凉湿润区的巨杉 | `base:wild_giant_tree`、`base:log_giant`、`base:sapling_giant`、`base:leaves_giant` | 一棵出大量原木，兼得树苗；有远行回报，也带回基地栽种 | 0 |

## B. 肥料、水与土壤

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| B1 堆肥 | 田里的残渣与饲养栏废料 | `base:biomass`、`base:composter`、`base:fertilizer` | 手工堆肥得肥料，1/4 份加 25 点养分，是所有种植循环的燃料 | 0 |
| B2 骨粉升级 | 淘汰家畜或模拟舱产出骨片 | `base:bone_meal`、`base:bone_shard`、`base:fertilizer`、`base:fertilizer_rich`、`base:farmland_rich`、`base:farmland` | 肥料加骨粉合成浓肥，农田升级为肥沃农田，养分库存翻倍，减少补肥次数 | 1 |
| B3 早期补水 | 没有水源的开局区域 | `base:rain_catcher`、`base:tool_watering_can`、`base:sink`、`base:water`、`base:tank`、`base:fluid_pipe` | 下雨攒水，洒水壶浇灌农田；进入稳定生产后换成照料器与管道 | 0 |
| B4 自动照料 | 田里要照看的作物变多 | `base:tender_t1`、`base:farmland`、`base:fertilizer`、`base:chest`、`base:tank`、`base:water` | 半径 4 格内自动补水补肥，不用手工巡田 | 1 |
| B5 气候调节 | 作物或蜂群停在“温度偏低一档”之类的提示 | `base:climate_probe`、`base:climate_hood_{temp_up,temp_down,humid_up,humid_down}_t2` | 探针读数、调节罩把窗口拨回合适档位，停工提示消失；是跨气候带种植的钥匙 | 0–2 |

## C. 种植与杂交

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| C1 种植收获 | 手里有种子 | `base:seed_{wheat,rye,rice,maize,carrot,cabbage,potato,bean,pumpkin,tomato,chili,melon,berry,barley,leek,beet,cotton,sunseed,herb,shroom,fiber}`、`base:crop_stick`、`base:farmland`、`base:crop_{wheat,rye,rice,maize,carrot,cabbage,potato,bean,pumpkin,tomato,chili,melon,berry,barley,leek,beet,cotton,sunseed,herb,shroom,fiber}`、`base:produce_{wheat,rye,rice,maize,carrot,cabbage,potato,bean,pumpkin,tomato,chili,melon,berry,barley,leek,beet,cotton,sunseed,herb,shroom}` | 种下、等阶段、收获，作物回到第 1 阶段继续长，一次种植反复收；收获物进入加工（G 类） | 0 |
| C2 作物架杂交 | 同一块地里有两株成熟作物 | `base:crop_stick_double`、`base:seed_<键>`、`base:climate_probe`、`base:tool_genome_scanner`、`base:atlas_breeding` | 相邻成熟作物每 30 秒检查杂交，空架长出新株；种子袋直接显示长势、结实、抗性，逐代提高 | 0 |
| C3 野生品系提纯 | 移栽得到的 2/2/2 野生品系 | `base:seed_bag_wild`、`base:crop_stick_double`、`base:seed_<键>` | 从野生品系出发杂交到 15 以上的满性状，是作物线的长期目标 | 0–2 |
| C4 基质作物 | 找到矿块与基质作物种子 | `base:seed_ore_{iron,copper,tin,lead,zinc,nickel,gold}`、`base:crop_ore_{iron,copper,tin,lead,zinc,nickel,gold}`、`base:ore_{iron,copper,tin,lead,zinc,nickel,gold}` | 种在对应矿块上方第二格，收获碎粉，每次至多 1；是不挖矿的慢速补充来源 | 2 |
| C5 农场管理器 | 农区手工收获太累 | `base:farm_manager_t2`、`base:farm_frame`、`base:farm_module_crop_t2`、`base:farm_module_tree_t2`、`base:farm_port_item_t2`、`base:farm_port_fluid_t2`、`base:fertilizer`、`base:water` | 5 至 15 格边长的农区自动补种与收获，收获物从物品口出，肥料与水从口进；作物与树都能管 | 2 |
| C6 温室阵列 | 露天与农场的占地和气候都不够 | `base:greenhouse_t3`、`base:greenhouse_t4`、`base:greenhouse_shell`、`base:greenhouse_slot`、`base:greenhouse_port_item`、`base:greenhouse_port_fluid`、`base:greenhouse_port_power`、`base:greenhouse_climate_module_t3`、`base:greenhouse_climate_module_t4`、`base:glass`、`base:cable_t3` | 每槽最多 64 株，收获按结实性状放大，不放置任何作物方块；面板显示缺水、缺肥与功率 | 3–4 |
| C7 温室果木 | 想要稳定的野果与树苗 | `base:greenhouse_slot_orchard_t4`、`base:sapling_fruit`、`base:wild_fruit` | 一槽一种果木，最多 16 株，产野果与树苗；不用占地果园 | 4 |

## D. 蜂群与蜂箱

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| D1 木制蜂箱 | 手里有母蜂与雄蜂 | `base:bee_princess`、`base:bee_drone`、`base:bee_queen`、`base:apiary_wood`、`base:comb_{field,shade}` | 放入即成蜂王，每 20 秒一个周期出蜂巢；寿命归零时产下母蜂与雄蜂，可以无限繁殖 | 0 |
| D2 离心分蜜 | 箱里堆起蜂巢 | `base:comb_{field,shade,nectar}`、`base:centrifuge_t1`、`base:honey`、`base:beeswax`、`base:propolis`、`base:fluid_honey` | 蜂巢分离为蜂蜜、蜂蜡、蜂胶；蜂蜡供早期密封与绝缘涂层，蜂胶是胶粘剂的生物来源 | 1 |
| D3 鉴定与纯化 | 想固定勤快、长寿这些性状 | `base:identify_bench`、`base:honey`、`base:bee_queen`、`base:atlas_breeding`、`base:tool_genome_scanner` | 1/4 份蜂蜜永久记下另一份等位；图鉴显示突变行，得不到的产物显示问号 | 0 |
| D4 突变收集 | 原野与林荫的亲本 | `base:comb_nectar`、`base:bee_queen`、`base:atlas_breeding`、`base:climate_probe` | 湿度不低于常时有概率突变出花蜜，隐性等位需继续繁殖纯合；图鉴点亮 | 0 |
| D5 手工蜂框 | 想在蜂箱里提产又没电 | `base:hive_frame_yield`、`base:hive_frame_life`、`base:hive_frame_climate`、`base:apiary_wood` | 耐久换加成，用完更换；让能级 0 的蜂场也有选择，通往工业蜂场的模块 | 0 |
| D6 工业蜂场 | 手工蜂箱的产量不够 | `base:apiary_industrial_t3`、`base:apiary_module_{yield,life,temp,humid,loop}`、`base:royal_jelly`、`base:cable_t3` | 4 个模块位叠加；循环模块让蜂群无人值守地进入下一代；面板合计倍率与功率 | 3 |
| D7 含矿蜂 | 找到矿根并有原野与林荫亲本 | `base:ore_root_{0,1,2,3,4}`、`base:comb_ore_{iron,copper,tin,lead,zinc,nickel,gold}`、`base:centrifuge_t1`、`base:apiary_wood` | 近旁矿根的成分含该金属时突变出含矿品种；离心得碎粉与尾砂，每蜂箱每周期至多 1 碎粉，仍走矿物处理线 | 2 |
| D8 授粉育树 | 蜂箱旁有两种树 | `base:pollen_cluster`、`base:leaves_{resin,fruit,frost,palm,maple,giant}`、`base:sapling`、`base:sapling_{resin,fruit,frost,palm,maple,giant}`、`base:leaves` | 蜂群或手持花粉团授粉，下次收获掉落混合树苗；材积、结实性状逐代提升 | 0 |
| D9 蜂蜡照明 | 手里有蜂蜡和纤维 | `base:beeswax`、`base:fiber`、`base:candle`、`base:dye_{red,orange,yellow,lime,green,teal,cyan,azure,blue,violet,magenta,rose}` | 做成蜡烛照明，染色后点缀基地；蜂蜡的日常用途 | 0 |

## E. 林木

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| E1 林木收获 | 树苗 | `base:sapling`、`base:log`、`base:planks`、`base:log_{resin,fruit,frost,palm,maple,giant}`、`base:planks_resin` | 按生长性状到期长成，离开也照常；五类基因位逐代择优 | 0 |
| E2 果木采果 | 果木或野生果木 | `base:wild_fruit_tree`、`base:sapling_fruit`、`base:wild_fruit`、`base:dish_pie_wheat_fruit`、`base:dish_sweet_fruit` | 结果性状高时每次收获更多野果，进入派与糖点 | 0 |
| E3 暖榈取纤维 | 暖至炽区 | `base:sapling_palm`、`base:log_palm`、`base:leaves_palm`、`base:fiber` | 树叶可割纤维，在不适合纤维草的地方也能得绳料 | 0 |
| E4 寒杉大材 | 寒带 | `base:sapling_frost`、`base:log_frost`、`base:leaves_frost` | 材积大，寒带的建材与燃料来源 | 0 |

## F. 甜味、油与调味

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| F1 枫糖 | 糖枫与汁嘴 | `base:sapling_maple`、`base:sap_tap`、`base:fluid_maple_sap`、`base:syrup_maple`、`base:sugar`、`base:tank` | 汁嘴持续渗出枫汁，煮成糖浆再熬成糖，是不占田的甜味来源 | 0 |
| F2 甜菜制糖 | 甜菜田 | `base:crop_beet`、`base:produce_beet`、`base:cookware_juicer`、`base:sugar`、`base:dish_sweet_*` | 压榨煮干得糖，进入糖点；是田里的甜味来源 | 0 |
| F3 榨油 | 葵籽田 | `base:produce_sunseed`、`base:cookware_juicer`、`base:fluid_plant_oil`、`base:tank` | 压榨得植物油；与工业类的早期润滑交界，由工业类确认 | 0 |
| F4 盐与香料 | 厨房想要更多风味 | `base:salt`、`base:drying_rack`、`base:produce_herb`、`base:produce_chili`、`base:spice_herb`、`base:spice_chili`、`base:dish_soup_*` | 晾晒得香料，汤与煎可以选配；盐来自矿物与流体类的蒸发线 | 0–1 |

## G. 加工、厨房与菜品

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| G1 谷物磨粉 | 收获的谷物整粒 | `base:produce_{wheat,rye,rice,maize,barley}`、`base:cookware_quern`、`base:flour_{wheat,rye,rice,maize,barley}`、`base:bran`、`base:fodder` | 磨出粉与麸皮，麸皮喂家畜，闭合饲养线 | 0 |
| G2 厨房搭建 | 想一键做菜 | `base:stove_hub`、`base:cabinet`、`base:sink`、`base:cookware_slot`、`base:kitchen_counter`、`base:cookware_{board,clay_pot,pan,earth_oven,juicer,ferment_jar,quern,steamer,churn}` | 灶台汇总相连厨具的存货；菜谱视图分“可以做/差一样/不可做”；缺哪项工艺面板直说 | 0 |
| G3 基础五类菜 | 厨房里有食材与工艺 | `base:dish_stew_*`、`base:dish_fry_*`、`base:dish_bake_*`、`base:dish_drink_*`、`base:dish_paste_*`、`base:meat_raw`、`base:egg`、`base:milk` | 炖、煎、饼、饮、酱五个模板的首批 70 道，饱足值随工艺数提高；是日常补给 | 0 |
| G4 汤沙拉粥面 | 想吃清淡与主食类 | `base:dish_soup_*`、`base:dish_salad_*`、`base:dish_porridge_*`、`base:dish_noodle_*` | 补上“蔬果为主”“整粒谷物”“面食”几类选择，为多样性提供更多不同菜品 | 0 |
| G5 派糖点蒸点 | 想要饱足更高的大菜 | `base:dish_pie_*`、`base:dish_sweet_*`、`base:dish_steam_*`、`base:cookware_steamer`、`base:butter` | 派的饱足最高，需要多种原料；糖点与蒸点补甜和主食 | 0–1 |
| G6 酿造 | 蜂蜜、浆果或大麦 | `base:dish_brew_*`、`base:cookware_ferment_jar`、`base:honey`、`base:produce_berry`、`base:produce_barley` | 蜜酒、果酒、麦酒，可饮用也计入多样；工业规模见 H 类 | 0 |
| G7 乳品加工 | 乳畜的鲜奶 | `base:milk`、`base:cookware_churn`、`base:cream`、`base:butter`、`base:cookware_ferment_jar`、`base:cheese`、`base:dish_salad_*`、`base:dish_pie_*` | 鲜奶变奶油、黄油、奶酪，丰富乳品这一类营养的来源 | 0 |
| G8 电灶与订单 | 厨房想批量做菜 | `base:stove_electric_t1`、`base:stove_hub`、`base:cable_t1`、`base:chest` | 电灶一次提供煮煎烤，接入物流后按订单排产；灶台仍是手工入口 | 1 |
| G9 宴席 | 多人同吃或想办聚会 | `base:feast_table`、`base:dining_table`、`base:dish_pie_*`、`base:dish_steam_*` | 放入大菜，邻近玩家各取一份，各自计入多样；餐桌只作陪衬 | 1 |

## H. 培养、基因与批量培育

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| H1 手工发酵 | 果泥与蜂蜜 | `base:ferment_vat`、`base:fruit_puree`、`base:honey`、`base:fluid_honey`、`base:biomass` | 缸里放进菌种配方，时长为培养罐 4 倍；能级 0 就能走通发酵线 | 0 |
| H2 菌种培养 | 想拿到稳定的菌种 | `base:incubator_t2`、`base:strain_{yeast,enzyme,culture,leach,lactic}`、`base:fruit_puree`、`base:honey` | 10 分钟一管所选菌种，不消耗，放入菌种位 | 2 |
| H3 培养罐 | 菌种在手 | `base:culture_vat_t3`、`base:culture_vat_shell`、`base:culture_vat_port_{fluid,item,power}`、`base:fluid_ethanol`、`base:fluid_extract`、`base:culture_medium`、`base:milk`、`base:cheese`、`base:strain_{yeast,enzyme,culture,lactic}` | 乙醇、提取液、培养基、奶酪凝乳按温度窗口连续产出；面板可设目标温度带 | 3 |
| H4 生物浸出 | 尾砂堆积 | `base:strain_leach`、`base:leach_residue`、`base:culture_vat_t3` | 从尾砂浸出主金属，副产浸出渣含伴生与痕量；与矿物处理交界 | 3 |
| H5 取样注入 | 想把某个好性状放进另一只个体 | `base:sampler_t2`、`base:gene_bank_t2`、`base:injector_t2`、`base:fluid_extract`、`base:fluid_vector`、`base:beeswax`、`base:mixer_t1`、`base:data_card` | 取出表现等位登记进基因库，调配载体液后定点改写，必成功；图鉴随基因库增长 | 2 |
| H6 驯化 | 想拓宽环境容差 | `base:acclimator_t3`、`base:acclimation_temp`、`base:acclimation_humid`、`base:royal_jelly`、`base:honey` | 每 10 分钟一份驯化剂，四次后容差加一档，上限 2；慢但不用先找高容差样本 | 3 |
| H7 诱变与品系模板 | 突变概率太低 | `base:mutagen_chamber_t4`、`base:mutagen`、`base:template_writer_t4`、`base:strain_template`、`base:data_card`、`base:gene_bank_t2` | 120 秒必定突变；模板按已登记等位写入，可反复用 | 4 |
| H8 批量培育 | 手里有品系模板 | `base:growth_vat_t5`、`base:strain_template`、`base:culture_medium`、`base:fluid_spent_medium`、`base:bee_princess`、`base:bee_drone` | 200 秒产出一只纯合个体；副产废培养液要预留输出空间，否则不开工并提示 | 5 |
| H9 花卉育色 | 想要特定颜色 | `base:flower_{red,orange,yellow,lime,green,teal,cyan,azure,blue,violet,magenta,rose}`、`base:dye_{red,orange,yellow,lime,green,teal,cyan,azure,blue,violet,magenta,rose}`、`base:flower_pot` | 花按色环取中点杂交，加工为同色相染料；纯观赏与建造用途 | 0 |

## I. 饲养、水产与生物产物

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| I1 圈养 | 野外的家畜 | `base:wild_herd_{dairy,fleece,fowl,swine}`、`base:pen_fence`、`base:trough`、`base:animal_{dairy,fleece,fowl,swine}`、`base:fodder` | 圈入栏中，手工喂养；每 4 格地面至多 1 只成年个体，防实体堆积 | 0 |
| I2 产物到厨房 | 饲养栏稳定运转 | `base:animal_{dairy,fleece,fowl}`、`base:milk`、`base:fleece`、`base:egg`、`base:feeder_t1`、`base:collector_t1`、`base:feed_mix`、`base:bran` | 饲料机补料、收集器送物流；配合饲料缩短周期，为厨房与纺织供料 | 0–1 |
| I3 繁殖与淘汰 | 栏内有两只同种成年个体 | `base:animal_{dairy,fleece,fowl,swine}`、`base:collector_t1`、`base:meat_raw`、`base:hide`、`base:feather`、`base:bone_meal` | 孕期后出幼体，满员暂停；超出保留数的成年个体被淘汰得肉、皮、羽毛、骨粉 | 0–1 |
| I4 水产 | 水域旁 | `base:fish_trap`、`base:fish_pond_t1`、`base:fish_raw`、`base:fodder`、`base:dish_fry_fish`、`base:dish_fry_fish_tomato` | 鱼篓慢速得鱼，养鱼塘吃饲料稳定产鱼，补充肉蛋类 | 0–1 |
| I5 纺织 | 绒毛、棉絮或纤维 | `base:fleece`、`base:produce_cotton`、`base:fiber`、`base:spinner`、`base:yarn`、`base:loom`、`base:cloth`、`base:hide` | 纺成纱线再织成布，早期过滤、绷带与旗帜的原料；皮用于鞣制类材料 | 0 |
| I6 生物档案与模拟 | 想要骨、丝而不想打怪 | `base:tool_sampling_needle`、`base:creature_archive`、`base:sim_pod_t4`、`base:bone_shard`、`base:silk_thread`、`base:culture_medium`、`base:cable_t4` | 采样针取档案，模拟舱按掉落表期望值产出；头目与唯一物品不可模拟，面板列出 | 2–4 |
| I7 蜂蜡与树脂的替代材料 | 早期要做密封、绝缘与涂层 | `base:beeswax`、`base:propolis`、`base:glue`、`base:rope`、`base:cloth`、`base:fiber` | 生物来源的早期替代材料，进入稳定生产后改用工业路线 | 0 |

## J. 饮食规则与节奏

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| J1 饱足节奏 | 世界创建时选饮食强度 | `base:preset_diet_relaxed`、`base:preset_diet_standard`、`base:preset_diet_strict` | 轻松不启用饱腹；标准每 4 分钟降 1 点；严格每 2 分钟降 1 点且菜品饱足 75%，作物与饲养周期 150%；全程不致死 | — |
| J2 营养均衡 | 想拿增益 | `base:buff_nutrient_{grain,produce,meat,dairy,balanced}` | 谷物、蔬果、肉蛋、乳品各自不低于 50 点得对应增益，四类都满得均衡增益；只加增益不扣 | — |
| J3 饮食多样 | 连续吃不同的菜 | `base:buff_variety_{t1,t2,t3}`、`base:atlas_cuisine`、`base:dish_*` | 最近 12 次进食的不同菜品数越多增益越高；食谱图鉴标记吃过什么，鼓励换菜 | — |
| J4 菜谱收集 | 想做遍所有模板 | `base:atlas_cuisine`、`base:dish_*`、`base:stove_hub` | 首次做出某道菜登记进食谱图鉴；菜谱视图标已做过 | 0 |

## K. 装饰与纯占位

下列条目不接入任何生产循环，设计篇与清单明确它们只做摆放或收纳，列在这里是为了确保每个 id 都有去处。

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| K1 田园摆设 | 想让基地像个农庄 | `base:scarecrow`、`base:planter_box`、`base:trellis`、`base:skep`、`base:flower_pot`、`base:grain_bin`、`base:hay_bale`、`base:dining_table`、`base:tool_basket` | 纯装饰或收纳；草垛压缩存草料，粮桶摆放谷物，手提篮采摘自动入篮；不参与杂交、不接物流 | 0 |
