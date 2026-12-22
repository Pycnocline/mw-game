# 工业核心：详细内容清单（材料、资源与杂项）

**状态**　提案，待维护者确认。关联任务 #158、#205。本篇是 [content.md](content.md) 的分册，含第 7 至 13 节：资源与矿物、材料与形态、组件与电路、工具、消耗品、流体、装饰。约定、档位含义与 id 规则见 [content.md](content.md)，玩法循环见 [content-loops.md](content-loops.md)，第三轮补充条目见 [content-supplement.md](content-supplement.md)。

## 7 资源与矿物

矿床由矿体和矿根组成，矿体用普通矿石块，矿根是不可开采的特殊块。各区域矿床表见世界类 `../world/region-ore-tables.md`。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:ore_coal | 煤矿石 | — | 燃料与碳粉来源。已登记 | ore |
| base:ore_copper | 铜矿石 | — | 导体材料主矿。已登记 | ore |
| base:ore_gold | 金矿石 | — | 高导电材料。已登记 | ore |
| base:ore_iron | 铁矿石 | — | 主线基础金属。已登记 | ore |
| base:ore_lead | 铅矿石 | — | 低温软金属。已登记 | ore |
| base:ore_nickel | 镍矿石 | — | 合金与中阶金属。已登记 | ore |
| base:ore_quartz | 石英矿石 | — | 晶体类材料来源。已登记 | ore |
| base:ore_sulfur | 硫矿石 | — | 化工原料。已登记 | chemistry |
| base:ore_tin | 锡矿石 | — | 青铜与低温金属。已登记 | ore |
| base:ore_zinc | 锌矿石 | — | 黄铜与镀层。已登记 | ore |
| base:ore_silver | 银矿石 | — | 高导电材料，材料表已有银，缺矿石块，新增 | 补·ore |
| base:ore_bauxite | 铝土矿石 | — | 铝的主矿，新增 | 补·ore |
| base:ore_chromium | 铬矿石 | — | 不锈钢与高档炉衬原料，新增 | 补·ore |
| base:ore_titanium | 钛矿石 | — | 高阶结构金属，新增 | 补·ore |
| base:ore_tungsten | 钨矿石 | — | 最高加工档金属，新增 | 补·ore |
| base:ore_uranium | 铀矿石 | — | 源棒原料，新增 | 补·culture-and-radiation |
| base:ore_clay | 黏土块 | — | 地表浅层的可开采块，耐火砖原料，无露头与矿根，需在世界类登记分布 | 查漏 |
| base:ore_root_0 | 矿根 | 0–4（×5） | 矿床中心的不可开采块，放钻机后永续产出。已登记，展开为 `ore_root_0` 至 `ore_root_4`，对应五个深度带或矿床类别 | ore |
| base:outcrop_<矿石> | 露头 | —（×16） | 矿床正上方的少量地表方块，外观提示主矿，每种矿石一种 | ore |
| base:oil_field | 油田 | — | 地下的不可开采特殊块，放抽油机后永续产出原油，位置由探测器显示 | 查漏 |
| base:oil_seep | 渗油 | — | 油田正上方的少量地表方块，外观提示油田 | 查漏 |
| base:specialty_frost_moss | 霜苔 | — | 特产材料。已登记，可作菌种样本的稀有来源 | culture-and-radiation |
| base:specialty_red_crystal | 红晶 | — | 特产材料。已登记 | 补·research |
| base:specialty_resin_vine | 树脂藤 | — | 特产材料。已登记，聚合物树脂的来源 | 补·materials |

## 8 材料与形态

### 8.1 形态

形态由材料属性推导，规则见 materials：金属全套九种，晶体五种，矿物两种（可熔的另有锭），聚合物五种。请求不存在的形态时加载器报告原因。含量单位为微份，1 份 = 120 微份。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:powder_<材料> | 粉 | 随加工档 | 1 份，粉碎与合成的基本形态 | materials |
| base:fines_<材料> | 碎粉 | 随加工档 | 1/4 份，手工损耗与选矿副产的返还形态，4 份可直接合成 1 份粉 | materials |
| base:ingot_<材料> | 锭 | 随加工档 | 1 份，熔炼的基本产物（晶体称晶块） | materials |
| base:plate_<材料> | 板 | 随加工档 | 1 份，压板机产物（晶体称切片） | materials |
| base:rod_<材料> | 杆 | 随加工档 | 1/2 份，车床产物 | materials |
| base:wire_<材料> | 线 | 随加工档 | 1/2 份，拉丝机产物，导体用 | materials |
| base:gear_<材料> | 齿轮 | 随加工档 | 3 份，成型机产物 | materials |
| base:tube_<材料> | 管 | 随加工档 | 2 份，成型机产物 | materials |
| base:molten_<材料> | 熔融（流体） | 随加工档 | 1 份 = 120 毫升，熔炼与铸造的中间态 | materials |

晶体的锭与板用 `base:boule_<材料>`（晶块）和 `base:slice_<材料>`（切片）代替 `ingot_`、`plate_`，其余形态同名。

### 8.2 材料表

材料表只写四项属性，形态由类别推导。下表每行一种材料，「可用形态」按类别展开。

| id（材料名） | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| copper | 铜 | 加工档 0，硬度 2，导电 | 金属，线缆与控制板导体 | materials |
| tin | 锡 | 加工档 0，硬度 1，导电 | 金属，低温软金属，合金原料 | materials |
| lead | 铅 | 加工档 0，硬度 1，不导电 | 金属，屏蔽与低温合金 | materials |
| solder | 焊料 | 加工档 0，硬度 1，导电 | 合金，锡与铅混成，分立元件与控制板连接用 | 查漏 |
| zinc | 锌 | 加工档 1，硬度 3，不导电 | 金属，黄铜原料 | materials |
| bronze | 青铜 | 加工档 1，硬度 4，不导电 | 合金，早期结构件 | materials |
| iron | 铁 | 加工档 1，硬度 5，不导电 | 金属，主线基础结构件 | materials |
| gold | 金 | 加工档 1，硬度 2，导电 | 金属，高可靠导体 | materials |
| silver | 银 | 加工档 1，硬度 2，导电 | 金属，高导电 | materials |
| brass | 黄铜 | 加工档 1，硬度 3，导电 | 合金，线缆接头与端口 | 补·materials |
| nickel | 镍 | 加工档 2，硬度 4，不导电 | 金属，中阶合金原料 | materials |
| steel | 钢 | 加工档 2，硬度 6，不导电 | 合金，中阶机壳 | materials |
| aluminum | 铝 | 加工档 2，硬度 3，导电 | 金属，轻型机壳与线缆 | 补·ore |
| stainless | 不锈钢 | 加工档 3，硬度 7，不导电 | 合金，化工容器与管道 | 补·chemistry |
| electrum | 琥珀金 | 加工档 2，硬度 2，导电 | 合金，金与银按比例混成，高导电线缆接头与高阶端口，合金炉产出 | 查漏·第三轮 |
| nichrome | 镍铬 | 加工档 3，硬度 6，导电 | 合金，镍与铬按比例混成，电热元件与二级炉衬的发热层，合金炉产出 | 查漏·第三轮 |
| platinum | 铂 | 加工档 4，硬度 3，导电 | 金属，只能从尾砂的痕量成分里分出，催化剂与高阶触点的原料，没有矿石块 | 查漏·第三轮 |
| chromium | 铬 | 加工档 3，硬度 8，不导电 | 金属，炉衬与不锈钢 | 补·structures |
| uranium | 铀 | 加工档 3，硬度 5，不导电 | 金属，源棒原料 | 补·culture-and-radiation |
| titanium | 钛 | 加工档 4，硬度 7，不导电 | 金属，高阶机壳与结构 | 补·ore |
| tungsten | 钨 | 加工档 5，硬度 9，不导电 | 金属，最高温炉衬与终局件 | 补·structures |
| quartz | 石英 | 加工档 1，硬度 7，不导电 | 晶体，五种形态 | ore |
| silicon | 硅 | 加工档 3，硬度 6，导电 | 晶体，晶片与芯片原料，破片以碎晶返还 | circuits |
| glass | 玻璃 | 加工档 1，硬度 3，不导电 | 晶体，五种形态；观察窗、洁净壁板与化工视窗的原料，由石英熔成。与已登记的 `base:glass` 方块不冲突，方块由切片合成 | 查漏 |
| coal | 煤 | 加工档 0，硬度 2，不导电 | 矿物，粉与碎粉，烟尘可再处理成碳粉 | structures |
| sulfur | 硫 | 加工档 0，硬度 1，不导电 | 矿物，粉与碎粉，化工原料 | 补·chemistry |
| stone | 石 | 加工档 0，硬度 4，不导电 | 矿物，粉与碎粉，破碎副产石粉 | 0004 |
| clay | 黏土 | 加工档 0，硬度 1，不导电 | 矿物，粉与碎粉，不可熔，只能烧成耐火砖 | 查漏 |
| plastic | 塑料 | 加工档 2，硬度 2，不导电 | 聚合物，绝缘与外壳 | chemistry |
| rubber | 橡胶 | 加工档 1，硬度 1，不导电 | 聚合物，线缆绝缘与密封 | 补·chemistry |
| resin | 树脂 | 加工档 0，硬度 1，不导电 | 聚合物，从树脂藤得到，塑料与橡胶的早期来源 | 补·materials |

展开数核对（第三轮后）：金属 21 种 × 9 形态 = 189；晶体 3 种 × 5 形态 = 15；矿物 4 种 × 2 形态 = 8；聚合物 3 种 × 5 形态 = 15；合计 227。第三轮新增琥珀金、镍铬、铂三种金属，各 9 形态共 27 个 id。

### 8.3 副产与中间物

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:slag | 炉渣 | — | 直接熔炼的声明损耗，不可回收，订单里单列 | ore |
| base:tailings | 尾砂 | — | 破碎洗选未回收的部分，可先存后补收 | ore |
| base:soot | 烟尘 | — | 冶炼与燃烧的副产物，送排放口，可再处理成碳粉 | structures |
| base:powder_carbon | 碳粉 | — | 烟尘再处理得到，也可由煤直接粉碎 | 补·structures |
| base:fines_silicon | 碎晶 | — | 芯片少出的部分返还，粉碎后重新拉晶 | circuits |
| base:hot_ingot | 热锭 | — | 配方温度 2,000 度及以上的产物的统称，带材料标记，只能进冷却位，冷却后变回对应的锭 | 补·structures（查漏） |

## 9 组件与电路

设备由机壳、控制板、功能件和线缆装配。每类组件各管一项能力，见 materials。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:casing_t1 | 机壳 | t1–t7 | 决定设备能级，即供电等级上限 | materials |
| base:control_board_t1 | 控制板 | t1–t7 | 决定并行工位，每高出设备能级一级加 1 个工位，最多加 2 个 | materials |
| base:drive_t1 | 驱动件 | t1–t7 | 旋转动力，比设备高至少一级时解锁超频档 | materials |
| base:actuator_t1 | 执行件 | t1–t7 | 推压与抓取，决定压板、成型等执行类工艺的能级 | materials |
| base:fluid_part_t1 | 流体件 | t1–t7 | 泵送，决定流体口每秒吞吐 | materials |
| base:wafer_g2 | 曝光片 | g2–g4（×3） | 光刻过、等着刻蚀的圆片，按工艺代命名 | circuits |
| base:chip_g2 | 芯片 | g2–g4（×3） | 每批 8 片，实际片数由开工时洁净度锁定（99 以上 8，95 至 98 为 7，90 至 94 为 6） | circuits |
| base:discrete_part | 分立元件 | — | 第 1 代控制板的配方原料 | circuits |
| base:substrate | 基板 | — | 塑料板与铜线压成的底板，控制板与分立元件的承载件 | 查漏 |
| base:wafer_blank | 原片 | — | 硅晶锭切出的圆片 | circuits |
| base:wafer_clean | 净片 | — | 洗净的原片 | circuits |
| base:wafer_doped | 掺杂片 | — | 打入杂质的净片 | circuits |
| base:wafer_filmed | 镀膜片 | — | 长好膜、等着光刻的圆片 | circuits |
| base:lead_frame | 引线框 | — | 铜板冲出的引脚骨架，封装用 | circuits |
| base:ic_mounted | 贴片坯 | — | 焊上裸片的引线框 | circuits |
| base:ic_wired | 键合坯 | — | 打好铜线的贴片坯 | circuits |
| base:ic_molded | 塑封坯 | — | 压好外壳、还没切筋的芯片 | circuits |
| base:ic_g2 | 成品芯片 | g2–g4（×3） | 封装好的芯片，做五至七档控制板 | circuits |

工艺代说明：第 g 代可制造能级 g、g+1、g+2 的控制板，同一能级的各代控制板是同一种物品。第 1 代不需要芯片，所以芯片与晶片只有 g2 至 g5。组件按 id 展开：机壳、控制板、驱动件、执行件、流体件各 7 档共 35 个，晶片与芯片各 4 个，分立元件 1 个，基板 1 个，合计 45 个。

## 10 工具

本表只列工业主线必需的手工路线工具。采集、战斗与通用工具归[工具类](../tools/README.md)。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:hammer | 手锤 | t0 | 手工锤板（3 锭成 2 板），损耗以碎粉返还 | materials |
| base:file | 锉刀 | t0 | 手工锉杆（1 锭成 1 杆）与手工齿轮，损耗以碎粉返还 | materials |
| base:prospector_t1 | 探测器 | t1–t3 | 一级 48 格显示位置与主矿，二级 96 格加成分，三级 160 格加剩余块数与矿根，结果写入游戏内地图 | ore |

## 11 消耗品与催化剂

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:refractory_brick | 耐火砖 | — | 炉衬每 20 批消耗 1 块，缺砖时不开新批 | structures |
| base:catalyst | 催化剂 | — | 化工催化床每 50 批消耗 1 份 | chemistry |
| base:culture_sample | 菌种样本 | — | 培养罐接种用，从特产稀有材料中获得，首件 | culture-and-radiation |
| base:source_rod_t1 | 源棒 | t1–t3 | 放进放射源仓，各档初始强度和半衰期不同，到期整段减半 | culture-and-radiation |
| base:source_rod_depleted | 衰竭源棒 | — | 强度减到 0 的源棒，可回收铀碎粉，保证守恒 | 补·culture-and-radiation |

## 12 流体

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:water | 水 | — | 洗选、冷却与蒸汽原料。已登记 | 0004 |
| base:crude_oil | 原油 | — | 分馏塔原料，每批 1,000 毫升 | chemistry |
| base:light_gas | 轻气 | — | 第 1 层馏分 100，可明确允许焚烧并单列损耗 | chemistry |
| base:naphtha | 石脑油 | — | 第 2 层馏分 300 | chemistry |
| base:light_oil | 轻油 | — | 第 3 层馏分 250，也是裂解的目标产物 | chemistry |
| base:heavy_oil | 重油 | — | 第 4 层馏分 250，裂解原料 | chemistry |
| base:bitumen | 沥青 | — | 第 5 层馏分 100 | chemistry |
| base:residue_oil_k1 | 塔底残油 | k1–k4（×4） | 按塔层数 k 存放，保留尚未分出的组成，只可由更高的塔继续分离 | chemistry |
| base:hydrogen | 氢 | — | 裂解耗材，轻度 20、重度 40 毫升 | chemistry |
| base:coolant | 冷却液 | — | 冷却器每块热锭耗 30 毫升，机房每秒耗 10 毫升 | structures |
| base:warm_water | 温水 | — | 冷却液加热后的回流，可循环 | structures |
| base:nutrient | 营养液 | — | 培养罐菌群翻倍所需 | culture-and-radiation |
| base:solvent | 溶剂 | — | 聚合与洗选的辅助流体，化工终端产物 | 补·chemistry |
| base:acid | 酸液 | — | 金属精炼与芯片蚀刻 | 补·circuits |
| base:fuel_oil | 燃料油 | — | 重油改质得到的燃料，供发电类设备 | 补·chemistry |
| base:oxygen | 氧 | — | 电解的另一半产物，供高温冶炼富氧与洁净车间换气，可排空，排空量单列损耗 | 查漏 |

熔融态流体按材料展开，见第 8.1 节的 `base:molten_<材料>`，共 24 个（21 种金属与 3 种聚合物）。

## 13 装饰与功能方块

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:shell_window | 观察窗 | — | 结构外壳位置可替换的透明格，不影响成形判断 | 补·structures |
| base:hazard_plate | 警示板 | — | 标记高温或放射区域的地板与墙面 | 补·structures |
| base:floor_grate | 格栅地板 | — | 车间地面，可走人，不影响洁净度 | 补·circuits |
| base:pipe_rack | 管线架 | — | 成排固定管道与线缆的支架 | 补·structures |
| base:industrial_lamp | 工业灯 | — | 车间照明，纯装饰，不接信号线 | 查漏 |
| base:catwalk | 检修步道 | — | 架在设备上方的步道，可走人，纯装饰 | 查漏 |
| base:stripe_floor | 划线地板 | — | 标出物流通道与工位的彩线地面，纯装饰 | 查漏 |
| base:tier_plaque | 档位铭牌 | — | 挂在设备旁的铭牌，显示该设备族与档位，纯装饰 | 查漏 |
