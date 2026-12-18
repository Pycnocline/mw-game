# 生物 · 玩法循环（补）

**状态**　提议，待维护者确认。关联任务 #205，是 [`content-loops.md`](content-loops.md) 的续篇，对应 `content-extra-*.md` 中的新增条目。书写约定同前篇；一个循环的写法为：循环名｜起点｜步骤涉及的 id｜产出与反馈｜档位。


## A. 采集与野外（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| A5 荒漠取水 | 炽至暖的干燥区开局 | `base:wild_cactus`、`base:tool_transplant_spade`、`base:crop_cactus`、`base:produce_cactus`、`base:rain_catcher`、`base:dish_soup_cactus` | 采仙人掌果得食物与 1/8 份水，没有水源的干燥区也能撑过开局；挖回种成作物后接入杂交；与集雨桶互补 | 0 |
| A6 沼泽与泥炭 | 湿润低地 | `base:wild_hive_marsh`、`base:comb_marsh`、`base:peat`、`base:soil_bog`、`base:wild_mushroom_patch` | 沼蜂巢离心得泥炭；泥炭压入泥土成沼泽土，湿度偏干的作物也能种；菇种在泥炭上周期缩短 20% | 0 |
| A7 野生果园与竹林 | 进入温带与暖带 | `base:wild_nut_tree`、`base:wild_citrus_tree`、`base:wild_grape_vine`、`base:wild_bamboo_grove`、`base:wild_cane_patch`、`base:nut`、`base:citrus`、`base:produce_grape`、`base:produce_bamboo`、`base:produce_cane` | 每个气候带至少有一种可直接采食的野外植物，且都能挖回或取苗成种；给出甜味、油、纸与竹材的最早来源 | 0 |
| A8 找巢 | 想要某个品种 | `base:tool_hive_locator`、`base:wild_hive`、`base:wild_hive_marsh`、`base:wild_hive_deep`、`base:wild_hive_frost`、`base:tool_hive_scoop` | 手持定位器指向最近的野生蜂巢，按已鉴定品种过滤；省去满世界找巢的杂务 | 0 |

## B. 肥料、水与土壤（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| B4 土壤改良 | 农田养分不够用 | `base:composter`、`base:soil_humus`、`base:soil_bog`、`base:peat`、`base:ash_plant`、`base:fertilizer`、`base:tool_soil_probe` | 堆肥桶出腐殖土与泥炭；草木灰回收烧剩的纤维；土壤探针显示养分、湿润与光照，排查停工原因 | 0 |
| B5 液肥与固氮 | 基地作物太多，手撒肥料太累 | `base:strain_fixer`、`base:culture_vat_t3`、`base:biomass`、`base:fluid_fertilizer`、`base:mixer_t1`、`base:tender_t1`、`base:greenhouse_module_fert_t3` | 固氮菌把生物质转成液肥；照料器与温室施肥模块直接吃管道里的液肥，肥料不再靠手工 | 2–4 |
| B6 木浆到纸 | 要写研究笔记与数据卡 | `base:produce_cane`、`base:sawdust`、`base:sawmill_t1`、`base:strain_cellulose`、`base:wood_pulp`、`base:paper`、`base:data_card` | 锯末与甘蔗渣打成木浆压成纸；纤维分解菌把多余的锯末转回生物质，形成木材线的小闭环 | 1–3 |

## C. 种植与杂交（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| C6 无人杂交 | 作物架手工杂交太慢 | `base:seed_extractor_t1`、`base:crop_breeder_t3`、`base:crop_synth_t4`、`base:fertilizer`、`base:fertilizer_rich`、`base:tool_genome_scanner` | 取种机保证不断种；杂交机在无随机之外按杂交表自动出子代；定向杂交台完全确定地叠加性状，不再靠运气 | 1–4 |
| C7 光照管理 | 阴处与夜间作物 | `base:shade_hood`、`base:grow_lamp_t1`、`base:crop_glowcap`、`base:produce_glowcap`、`base:crop_shroom`、`base:peat` | 遮光罩让夜间作物白天也长；补光灯让洞穴种昼间作物；荧光菇既是作物又是光源 | 0–1 |
| C8 温室强化 | 温室槽数不变但想要更多产出 | `base:greenhouse_module_growth_t3`、`base:greenhouse_module_fert_t3`、`base:greenhouse_module_harvest_t4`、`base:greenhouse_slot_timber_t4`、`base:greenhouse_slot_orchard_t4` | 三种强化模块分别缩短阶段、自动施肥、提高产出；林木槽让木材也可以在温室里批量出 | 3–4 |
| C9 饮品与甜品作物 | 想要不同的味道 | `base:crop_{coffee,tea,cocoa,hops,grape,peanut,cucumber,garlic,bamboo,cactus,flax,cane}`、`base:seed_*`、`base:produce_*` | 每种新作物按各自气候窗口分布在不同区域，鼓励到处寻找种子；产物进入第 F、G 组循环 | 0 |

## D. 蜂群与蜂箱（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| D6 功能蜂种链 | 基础三蜂种稳定后 | `base:comb_{sugar,milk,wax,fruit,seed,compost,bone,oil,ferment,amber,silk}`、`base:bee_princess`、`base:bee_drone`、`base:apiary_wood`、`base:centrifuge_t1` | 由原野、林荫、花蜜依次突变，近旁方块与流体作为催化；蜂巢离心得糖、鲜奶、果泥、肥料、骨粉、油、乙醇、树脂与丝线，补足田间之外的基础资源 | 2–3 |
| D7 染色与野生蜂种 | 要染料而不想等花色杂交 | `base:comb_{dye_red,dye_yellow,dye_blue}`、`base:comb_{frost,marsh,deep}`、`base:flower_{red,yellow,blue}`、`base:dye_{red,yellow,blue}` | 三原色蜂近旁种对应的花后突变；霜、沼、洞三种野生蜂种各有产物，寒带、湿地、洞穴各有专属奖励 | 0–3 |
| D8 蜂框与稳定 | 想保持或加速突变 | `base:hive_frame_{humid,mutate,stable}`、`base:apiary_module_{mutate,stable,pollinate,sieve}`、`base:mutagen`、`base:apiary_industrial_t3` | 增变加速突变，稳定锁住已纯化的品系，授粉模块扩大授粉半径，筛粉模块自动收花粉团；增变消耗诱变剂，稳定与增变互斥 | 0–3 |

## E. 林木（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| E5 坚果与柑橘 | 凉至炽带想要果实 | `base:sapling_{nut,citrus}`、`base:log_{nut,citrus}`、`base:leaves_{nut,citrus}`、`base:nut`、`base:citrus`、`base:wild_{nut,citrus}_tree`、`base:tool_grafter` | 野生树取苗、种下、嫁接刀对授粉树叶必出混合树苗；坚果榨油，柑橘作蜜饯与冻点 | 0 |
| E6 苗圃育种 | 不想守着蜂群等授粉 | `base:nursery_t2`、`base:sapling*`、`base:tool_grafter`、`base:greenhouse_slot_timber_t4` | 苗圃用两棵不同品种树苗直接出混合树苗；纯化后的品系放进林木槽批量出木材 | 2–4 |
| E7 锯木 | 木材线上量大 | `base:sawmill_t1`、`base:log*`、`base:planks*`、`base:sawdust`、`base:wood_pulp` | 锯木台比手工多出 25% 木板并出锯末；锯末进木浆或纤维分解菌 | 1 |

## F. 甜味、油、调味与饮品（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| F4 咖啡与茶 | 想要一杯热饮 | `base:crop_{coffee,tea}`、`base:produce_{coffee,tea}`、`base:cookware_quern`、`base:drying_rack`、`base:coffee_ground`、`base:tea_dried`、`base:dish_infuse_*` | 咖啡豆磨粉、茶叶晾干，煮成冲泡饮品；加奶与糖变化多，纳入饮食多样次数 | 0 |
| F5 巧克力与甜品 | 想要点心 | `base:crop_cocoa`、`base:produce_cocoa`、`base:cocoa_powder`、`base:chocolate`、`base:sugar`、`base:dish_{cake,cookie}_*` | 可可豆磨粉与糖煮成巧克力，进蛋糕与饼干；糖来自甜菜、甘蔗、枫糖或糖蜂 | 0–1 |
| F6 酿造扩展 | 酒类想要多一些 | `base:crop_{hops,grape}`、`base:produce_{hops,grape}`、`base:dish_brew_{grape,hops}`、`base:strain_acetic`、`base:vinegar`、`base:fluid_ethanol` | 葡萄酒与酒花麦酒补两种酿；乙醇经醋菌得醋，用于腌制；蒸馏与烈酒归能源与工业类，不做 | 0–3 |
| F7 亚麻与油料 | 纤维与油都缺 | `base:crop_{flax,peanut,sunseed}`、`base:produce_{flax,peanut,sunseed}`、`base:nut`、`base:fluid_plant_oil`、`base:spinner` | 亚麻纺纱出量更高；花生、坚果、葵籽都能榨油，选择由气候决定 | 0 |

## G. 加工、厨房与菜品（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| G6 冷链与冻点 | 要做冰品 | `base:comb_frost`、`base:ice_shard`、`base:cookware_icebox`、`base:cold_cabinet_t1`、`base:cream`、`base:dish_frozen_*` | 霜蜂巢或寒带采冰得冰屑，冰盒手工做冻点；冷柜通电后不耗冰屑并兼作储物 | 0–1 |
| G7 素食蛋白 | 不想养家畜 | `base:produce_bean`、`base:salt`、`base:tofu`、`base:cookware_quern`、`base:cookware_clay_pot`、`base:dish_{fry_tofu,stirfry_tofu_bean,skewer_tofu_leek,burger_tofu}` | 豆磨浆加盐煮成豆腐，计入肉蛋类，凑齐营养不必有饲养栏；也是煎、炒、串、夹的原料 | 0 |
| G8 快餐与宴席 | 外出前要备餐 | `base:dish_{stirfry,skewer,burger,flatbread,rice}_*`、`base:lunch_box`、`base:feast_table`、`base:stove_electric_t1` | 新模板饱足值高，饭盒装 9 道，宴席桌让同伴各吃一份；探险备餐与聚餐有了固定做法 | 0–1 |
| G9 腌制与保存 | 蔬果吃不完 | `base:produce_cucumber`、`base:salt`、`base:vinegar`、`base:cookware_ferment_jar`、`base:dish_pickle_*` | 蔬果切后加盐发酵成腌菜；醋让同一道菜记为另一道，扩大图鉴；不涉及腐烂机制 | 0–3 |
| G10 厨房扩建 | 厨具越摆越多 | `base:kitchen_floor`、`base:kitchen_counter`、`base:cold_cabinet_t1`、`base:stove_hub`、`base:cabinet` | 地砖把相隔 4 格内的厨房方块连起来，冷柜加入后仍受 32 个方块上限限制，规划取舍成为乐趣 | 0–1 |

## H. 培养、基因与批量培育（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| H10 诱变与蛋白线 | 诱变剂要手工调配 | `base:mutagen_maker_t3`、`base:fluid_extract`、`base:mutagen`、`base:liquefier_t2`、`base:fluid_protein`、`base:strain_culture`、`base:culture_medium` | 合成机让诱变剂不再手工配；蛋白液化机把肉蛋类打成蛋白液，培养基用量减半，把家畜线接进基因线 | 2–3 |
| H11 批量注入 | 要改的基因位太多 | `base:injector_array_t3`、`base:fluid_vector`、`base:gene_bank_t2` | 一次改至多 3 个基因位，省 20% 载体液；基因位数仍受已登记等位限制 | 3 |

## I. 饲养、水产与装饰（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| I8 大型养鱼与盆景 | 想要稳定的鱼与摆设 | `base:fish_pond_t3`、`base:feed_mix`、`base:fish_raw`、`base:bonsai`、`base:tile_ceramic`、`base:glass_pigmented` | 5×5 水域稳定出鱼，接物流；盆景、釉陶砖与彩绘玻璃只做装饰，染色用 12 色染料 | 1–3 |

## J. 饮食规则与节奏（补）

| 循环 | 起点 | 步骤涉及的 id | 产出与反馈 | 档位 |
| --- | --- | --- | --- | --- |
| J5 份量与提示 | 吃饭想有区分 | `base:rule_meal_class`、`base:rule_hunger_status`、`base:rule_food_tooltip`、`base:rule_nutrient_panel`、`base:rule_recipe_sort` | 份量决定进食时长；状态栏五档文字提示；悬浮提示显示吃过几次；营养面板与菜谱排序方便规划；全是显示，不带减益 | — |

## 汇总

| 组 | 新增循环数 |
| --- | ---: |
| A | 4 |
| B | 3 |
| C | 4 |
| D | 3 |
| E | 3 |
| F | 4 |
| G | 5 |
| H | 2 |
| I | 1 |
| J | 1 |
| 合计 | 30 |
