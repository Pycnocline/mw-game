# 魔法类详细内容清单（二）研究、附魔、消耗品、材料、装饰

**状态**　提案，待维护者确认。关联 #163。本篇为 content.md 的分册，含第 6、8、9、10、11 节；总览、玩法循环与取舍见 [`content.md`](content.md)。

## 6. 研究与知识物品

研究项为数据标识，不是物品；共享研究进度按团队计。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:harmony_scanner` | 谐谱读取仪 | t1 | 手持，显示物品或方块的谐谱与来源配方 | `essence-research` |
| `base:research_log` | 研究笔记 | t1 | 记录已登记样本与待解锁研究，团队共享 | `essence-research` |
| `base:research_essence_basic` | 研究项：谐质基础 | — | 解锁谐锅、析谐炉、谐罐（数据标识） | `essence-research` |
| `base:research_infusion_basic` | 研究项：注谐入门 | — | 解锁注谐台与稳定度规则（数据标识） | `essence-research` |
| `base:research_field_basic` | 研究项：谐场勘测 | — | 解锁谐场塔与读数牌（数据标识） | `essence-research` |
| `base:research_network_link` | 研究项：谐质联网 | — | 解锁谐质元件、供给口（数据标识） | `essence-research` |
| `base:research_automation_arm` | 研究项：注谐自动化 | — | 解锁机械臂（数据标识） | `essence-research` |
| `base:research_node_craft` | 研究项：谐场核制造 | — | 解锁谐场核（数据标识） | `essence-research` |
| `base:research_life_altar` | 研究项：生质灌注 | — | 解锁祭坛与反应釜（数据标识） | `essence-research` |
| `base:research_ritual_basic` | 研究项：环境仪式 | — | 解锁环境祭台、法阵、熬釜（数据标识） | `essence-research` |
| `base:research_overcharge` | 研究项：超限强化 | — | 解锁超限台（数据标识） | `essence-research` |
| `base:research_merge_equip` | 研究项：装备合并 | — | 解锁合并台（数据标识） | `essence-research` |
| `base:research_augment` | 研究项：机体改装 | — | 解锁改装舱（数据标识） | `essence-research` |
| `base:research_replicate` | 研究项：样本复制 | — | 解锁复制舱（数据标识） | `essence-research` |
| `base:research_wand_craft` | 研究项：谐导棒 | — | 解锁棒身与端帽（数据标识） | `essence-research` |
| `base:research_corrupt_alloy` | 研究项：蚀钢冶炼 | — | 解锁蚀钢与蚀钢工具（数据标识） | `essence-research` |
| `base:research_remote_ops` | 研究项：远程操作 | — | 解锁中继口等（数据标识） | `essence-research` |
| `base:field_surveyor` | 谐场勘测仪 | t1 | 手持，显示所在区与相邻 8 区的谐场当前值、上限与恢复；不耗能（提议） | `essence-research` |
| `base:research_weaving` | 研究项：纺织选矿 | — | 解锁纺纱机、织布机、缝纫台、谐质富集台、染色缸（数据标识） | `essence-research` |
| `base:research_knowledge_conv` | 研究项：知识转化 | — | 解锁资料机、频码共享箱、恒流水罐（数据标识） | `knowledge-conversion` |
| `base:research_signal_ctrl` | 研究项：谐量信号 | — | 解锁谐量比较器、滞回开关、需求回传线、失稳指示灯、谐质阀（数据标识） | `signal-essence-automation` |
| `base:research_free_essence` | 研究项：游离谐处置 | — | 解锁泄放口、稳谐砖压机、衰谐堆（数据标识） | `warp-events` |
| `base:research_small_gen` | 研究项：小型发生器 | — | 解锁灰渣炉、温差桩、秸秆炉、熔渣堆、光束中继与分流镜（数据标识） | `flower-mana-network` |
| `base:research_area_device` | 研究项：区域装置 | — | 解锁区域收割、种植、吸附、照明、灌溉装置（数据标识） | `life-essence-altar` |
| `base:research_ritual_adv` | 研究项：高阶仪式 | — | 解锁半径 5、7 的法阵，以及二、三阶仪式（数据标识） | `ritual-circles` |
| `base:research_trinket` | 研究项：护符 | — | 解锁护符位与三种护符（数据标识） | `body-augment-slots` |
| `base:research_wand_focus` | 研究项：棒头 | — | 解锁棒头位与三种棒头（数据标识） | `wand-industrial-assembly` |
| `base:research_module_adv` | 研究项：进阶模块 | — | 解锁丰采、自熔、精取、谐修与护甲模块（数据标识） | `enchantment-overcharge` |

## 8. 附魔与升级

采用模块代替随机附魔；超限与合并是数据规则。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:module_speed` | 工具模块：采掘速度 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:module_range` | 工具模块：范围 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:module_save` | 工具模块：耐久节省 | t1-t3 | 普通上限 3 级，另可超限至多 2 级 | `enchantment-overcharge` |
| `base:overcharge_1` | 超限一级成本 | — | 刚 16、炽 16，每工具超限合计不超过 3 | `enchantment-overcharge` |
| `base:overcharge_2` | 超限二级成本 | — | 刚 32、炽 32；拆下返还一半 | `enchantment-overcharge` |
| `base:module_slot_tool` | 工具模块位 | — | 工具上放模块的位置（数据） | `enchantment-overcharge` |
| `base:module_blank` | 空白模块 | t1-t3 | 压机冲压的模块基座，装入后成各类模块 | `enchantment-overcharge` |
| `base:module_yield` | 工具模块：丰采 | t2 | 每 4 次采掘额外 +1 份产出，确定性、不掷骰；普通上限 2 级，可超限 | `enchantment-overcharge` |
| `base:module_smelt` | 工具模块：自熔 | t2 | 采掘所得若有熔炼配方则直接熔成，每次多耗 1 点耐久，不耗燃料（提议） | `enchantment-overcharge` |
| `base:module_precise` | 工具模块：精取 | t2 | 按原样取下方块本体，多耗 2 点耐久（提议） | `enchantment-overcharge` |
| `base:module_mend` | 工具模块：谐修 | t3 | 背包有谐导棒时，每 30 秒耗刚 1 修复 1 点耐久（提议） | `enchantment-overcharge` |
| `base:module_slot_armor` | 护甲模块位 | — | 谐织盔甲上放模块的位置，每件 2 个（数据） | `enchantment-overcharge` |
| `base:module_cushion` | 护甲模块：缓冲 | t2 | 靴子专用，免除摔落伤害（提议） | `enchantment-overcharge` |
| `base:module_gill` | 护甲模块：水行 | t2 | 头盔专用，水下呼吸时长 ×3（提议） | `enchantment-overcharge` |
| `base:module_pace` | 护甲模块：疾行 | t2 | 护腿专用，步行速度 +10%，不附带负面状态（提议） | `enchantment-overcharge` |

## 9. 消耗品

药剂只做效率类增益，无负面状态。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stabilizer_brick` | 稳谐砖 | t2 | 投入失稳注谐台，计数清零并恢复开工 | `warp-events` |
| `base:brew_base_swift` | 熬釜基料：速作 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_light` | 熬釜基料：轻足 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_hardy` | 熬釜基料：坚韧 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_base_keen` | 熬釜基料：明视 | t1 | 占 2 点，决定药剂效果种类 | `ritual-circles` |
| `base:brew_mod_extend` | 熬釜修饰：延时 | t1 | 占 1 点，时长 ×2 | `ritual-circles` |
| `base:brew_mod_amplify` | 熬釜修饰：增强 | t1 | 占 2 点，强度 +1 | `ritual-circles` |
| `base:brew_mod_spread` | 熬釜修饰：扩散 | t1 | 占 2 点，变范围效果 | `ritual-circles` |
| `base:potion_swift` | 速作药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_light` | 轻足药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_hardy` | 坚韧药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_keen` | 明视药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:organic_waste` | 有机废料 | — | 腐烂食物、作物残渣等，反应釜原料 | `life-essence-altar` |
| `base:cleansing_cloth` | 抹净布 | t1 | 一次性消耗：清除一台装置上的绑定与频码标记（中继口绑定、共享箱频码、谐场核归属），不清除失稳计数、不返还成本（提议） | `node-crafting` |
| `base:repair_paste_infused` | 灌质修复剂 | t2 | 工作台修理“待修”工具 | `life-essence-gear` |
| `base:potion_bottle` | 药瓶 | t1 | 熬釜出药的容器，空瓶可回收；熬釜一次出 1 瓶（提议） | `ritual-circles` |
| `base:brew_base_deft` | 熬釜基料：巧手 | t1 | 占 2 点，药效为手工制作耗时 −20% | `ritual-circles` |
| `base:brew_base_forage` | 熬釜基料：采集 | t1 | 占 2 点，药效为手工采集耗时 −20% | `ritual-circles` |
| `base:brew_mod_concentrate` | 熬釜修饰：浓缩 | t1 | 占 2 点，一次出 2 瓶（提议） | `ritual-circles` |
| `base:potion_deft` | 巧手药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |
| `base:potion_forage` | 采集药剂 | t1 | 熬釜产出的工作效率类药剂 | `ritual-circles` |

## 10. 材料

矿晶沿用矿种分组，`base:ore_cluster_<矿种>`；基础金属沿用材料形态模板（`base:<材料>_<形态>`）。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stable_core` | 稳频元件 | t2 | 谐场核的主材，也有注谐路线 | `node-crafting` |
| `base:decay_steel_ingot` | 蚀钢锭 | t3 | 注谐产物，稳定度 80，副产游离谐 2 | `corruption-tier-gear` |
| `base:infused_steel_ingot` | 灌质钢锭 | t2 | 1 块钢锭灌注 500 毫升生质 | `life-essence-gear` |
| `base:fiber` | 纤维 | t0 | 纺纱原料 | `fiber-weaving-equipment` |
| `base:yarn` | 纱 | t1 | 4 份纤维纺成 1 卷 | `fiber-weaving-equipment` |
| `base:cloth` | 布 | t1 | 6 卷纱织成 1 匹 | `fiber-weaving-equipment` |
| `base:ore_cluster_iron` | 铁矿晶 | t2 | 1 块矿石加刚 4，粉碎得 3 份矿粉 | `fiber-weaving-equipment` |
| `base:ore_cluster_copper` | 铜矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_tin` | 锡矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_lead` | 铅矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_gold` | 金矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_zinc` | 锌矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_nickel` | 镍矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:ore_cluster_silver` | 银矿晶 | t2 | 同上 | `fiber-weaving-equipment` |
| `base:harmony_dust` | 谐粉 | t1 | 谐锅与析谐副产的细粉，供熬釜与注谐辅料 | `essence-research` |
| `base:node_cap` | 谐场核基座 | t3 | 放置谐场核的专用底座 | `node-crafting` |
| `base:rune_blank` | 空白符文 | t2 | 雕刻容量或速度符文的坯料 | `life-essence-altar` |
| `base:herb_bundle` | 药草束 | t1 | 农业产出的草药捆，熬釜基料的原料（农业类登记其来源） | `ritual-circles` |
| `base:wand_focus_blank` | 空白棒头 | t2 | 压机冲压的坯料，刻入后成各类棒头 | `wand-industrial-assembly` |
| `base:resonance_crystal` | 共振晶 | t2 | 注谐产物，稳定度 50，清单为韧 10、铸 10；棒头、护符与高阶注谐的辅料（提议） | `essence-research` |

## 11. 装饰方块

可选内容，后续与建筑类别统一。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:deco_stone_brick` | 谐纹石砖 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_glass` | 谐纹玻璃 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_lamp` | 谐灯 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_pillar` | 祭坛立柱 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_floor` | 仪式地砖 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_banner` | 谐纹旗 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:infusion_frame_t1` | 注谐台框架 一级 | t1 | 注谐台外观件，不改变功能 | `infusion-interface` |
| `base:infusion_frame_t2` | 注谐台框架 二级 | t2 | 注谐台外观件，不改变功能 | `infusion-interface` |
| `base:infusion_frame_t3` | 注谐台框架 三级 | t3 | 注谐台外观件，不改变功能 | `infusion-interface` |
| `base:deco_slab` | 谐纹石半砖 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_stairs` | 谐纹石阶 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_wall` | 谐纹石墙 | t0 | 纯装饰，无功能，同质材可染色 | `ritual-circles` |
| `base:deco_chandelier` | 谐纹吊灯 | t0 | 纯装饰，仅发光 | `ritual-circles` |
| `base:deco_glyph_floor` | 刻纹地面 | t0 | 纯装饰；不参与法阵判定，法阵只认法阵刻线 | `ritual-circles` |
| `base:deco_crystal_lamp` | 晶灯 | t0 | 纯装饰，仅发光，同质材可染色 | `ritual-circles` |
