# 工具与辅助 · 内容清单 · 玩法循环

**状态**　提案，待维护者确认。关联 Issue #165。

本文件把前面各子文件登记的条目串成玩家真正会重复做的循环。每行一个循环：起点是玩家为什么开始，步骤涉及的标识按先后写出（成组展开的标识按原样写，如 `base:look_stone_{...}` 表示整组），产出与反馈是玩家看到的变化，解锁档位写首次可玩的阶段（G0 至 G4、I1 至 I5）与能级。全部条目至少出现在一个循环里；设计稿首版不做或本轮标“首版不做”的条目集中放在第 9 节，不参与循环。

阅读方式：同一循环里的标识不一定一次用完，靠前的先出现。同一条目被多个循环引用是正常的，说明它是枢纽（如 `base:wrench`、`base:ui_look_info`）。

## 1. 工具升级与改装

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| T01 | 手工成形 | 开局没有工具，需要挖第一块石头 | `base:workbench`、`base:pattern_{part}`、`base:carving_bench`、`base:toolmat_wood`、`base:toolmat_flint`、`base:toolmat_bone`、`base:blade_{shape}_{mat}`、`base:handle_{hmat}`、`base:binding_{mat}`、`base:tool_pickaxe`、`base:tool_axe`、`base:tool_shovel`、`base:tool_knife` | 纸样压出部件，组装出第一把镐与斧；准星信息显示可挖等级 | G0 / t0 |
| T02 | 熔炼与浇铸升级 | 木工具挖不动铜矿，需要更高硬度 | `base:melt_pool`、`base:casting_table`、`base:mold_{part}`、`base:toolmat_bronze`、`base:toolmat_iron`、`base:toolmat_steel`、`base:toolmat_nickel_steel`、`base:tool_hammer` | 铸模第一次由木部件压出，之后反复使用；工具硬度等级上升，挖到新矿 | G1 至 G3 / t1–t3 |
| T03 | 高阶材料 | 要进入深层或更高硬度矿 | `base:toolmat_titanium`、`base:toolmat_tungsten`、`base:binding_{mat}`、`base:handle_{hmat}` | 硬度取档位与 4 的较小值，耐久与特性成为区分点 | I3 以后 / t4–t5 |
| T04 | 损坏与修复 | 工具耐久归零，变为损坏状态 | `base:repair_bench`、`base:repair_kit`、`base:workbench`、`base:ui_durability_bar` | 耐久条变灰，修复台拆下改装件返还一半材料；野外用修补包补 25% 耐久先撑一段 | G1 / t1 |
| T05 | 特性取舍 | 想知道换哪种材料更划算 | `base:trait_{tough,light,conductive,regen,keen}`、`base:training_dummy`、`base:tool_sword`、`base:tool_spear`、`base:tool_knife` | 木桩显示每次伤害与每秒伤害，直观比较锋利、轻巧等特性 | G1 / t0 |
| T06 | 熟练度积累 | 同一把工具用久了 | `base:mastery_level_{2,3,4,5}`、`base:ui_look_info` | 2 级加槽，3 级加效率，4 级再加槽，5 级淬炼硬度等级加 1，只有一次 | G2 / t2 |
| T07 | 改装槽扩展 | 想让一把主力工具更强 | `base:mod_haste_{1,2,3}`、`base:mod_reinforce_{1,2,3}`、`base:mod_timber`、`base:precision_kit`、`base:mod_bench` | 每把工具 3 槽，熟练度最多再加 2 槽，改装台再加 1 槽，满配 6 槽；加速合计上限 +30%，加固合计上限 +50% | G3 / t1–t3 |
| T08 | 喷灯作业 | 需要在现场熔接或加热 | `base:blowtorch`、`base:canister_copper`、`base:pack_expedition` | 燃料直接取自背囊油罐，不用回基地补给 | G2 / t2 |

## 2. 盔甲、饰品与随身

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| W01 | 护甲组装 | 夜晚被击中开始掉血 | `base:plate_{slot4}_{amat}`、`base:lining_{leather,cloth,wire_mesh}`、`base:fastener_{plain,bronze,steel,titanium}`、`base:armor_{slot4}`、`base:leather`、`base:cloth`、`base:wire_mesh` | 4 部位按甲片、衬里、扣件组装，护甲值总和在背包界面显示；扣件决定特性 | G4 / t0–t4 |
| W02 | 护甲改装与展示 | 护甲有 2 个空槽，想下洞或下矿 | `base:armor_mod_fireproof`、`base:armor_mod_featherfall`、`base:armor_mod_night_lens`、`base:armor_mod_breath`、`base:armor_stand` | 按任务换装，护甲架整套摆放便于换装 | G4 / t2–t3 |
| W03 | 盾牌格挡 | 洞穴里被远程敌人打得太疼 | `base:shield_{wood,bronze,steel,titanium}`、`base:mob_slinger`、`base:mob_lurker` | 举盾格挡满值 100 起，格挡值耗尽盾牌放下；提示剩余格挡值 | G4 / t0–t4 |
| W04 | 动力服成套 | 要在工厂区高效作业 | `base:suit_battery_t2`、`base:suit_drill_t2`、`base:suit_thruster_t3`、`base:suit_shield_chest_t4`、`base:charge_dock` | 电池给其他部件充电，推进背带限地表以上 64 格，电量耗尽缓降 | I2 至 I4 / t2–t4 |
| W05 | 饰品搭配 | 6 个饰品格要取舍 | `base:slot_{head,necklace,ring,belt,charm}`、`base:trinket_magnet_ring_{1,2,3}`、`base:trinket_miner_ring_{1,2,3}`、`base:trinket_crafter_ring_{1,2,3}`、`base:trinket_swift_belt_{1,2,3}`、`base:trinket_compass_necklace`、`base:trinket_featherfall_charm` | 同一效果类只取最高一件，死亡不掉落；戒指两格在吸取、挖掘、返料间选 | G3 / t1–t3 |
| W06 | 夜间与照明饰品 | 夜晚太黑 | `base:trinket_night_visor`、`base:trinket_headlamp`、`base:armor_mod_night_lens`、`base:ui_darkness_option` | 头饰槽二选一：画面提亮或身周光照；与头盔镜片不叠加 | G1 / t2–t3 |
| W07 | 背包升级 | 9 格不够用 | `base:pack_cloth`、`base:pack_leather`、`base:pack_reinforced`、`base:rope`、`base:clasp_{copper,steel}`、`base:synthetic_cloth`、`base:ui_pack_filter` | 升级配方保留内容，捡拾过滤最多 9 种，不会被杂物塞满 | G0 至 G3 / t0–t2 |
| W08 | 远行营地 | 要在野外过一夜 | `base:pack_expedition`、`base:canister_copper`、`base:pack_hose`、`base:field_bedroll`、`base:campfire`、`base:ui_mob_info` | 营火亮度 12 且周围敌对不生成，睡袋让睡觉计数过夜，软管从湖里取水入罐 | G4 / t1–t2 |

## 3. 建造、蓝图与区域建造

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| B01 | 手工到延展杖 | 手放太慢 | `base:wand_{wood,copper,steel}`、`base:ui_wand_mirror`、`base:measure_tape` | 一次 9 / 25 / 64 块，镜像放置对称结构；卷尺规划尺寸 | G1 起 / t0–t3 |
| B02 | 外观与染色 | 想让建筑不再灰一片 | `base:chisel`、`base:look_stone_{brick,cobble,smooth,tile,chiseled,mossy,cracked,pillar}`、`base:look_planks_{board,parquet,herringbone,crate,lattice,weathered}`、`base:look_basalt_{polished,brick,tile,column,rough,ribbed}`、`base:look_glass_{framed,tinted,pane,frosted}`、`base:look_log_{bark,stripped,ringed,beam}`、`base:look_concrete_{smooth,panel,grooved,hazard,riveted,tiled}`、`base:look_brick_{red,plain,herringbone,glazed,arched}`、`base:look_ceramic_{white,checker,mosaic,subway,glazed}`、`base:concrete`、`base:brick`、`base:ceramic_tile`、`base:brush_paint`、`base:tint_{color8}`、`base:paint_{color8}` | 雕刻刀切换外观不耗材料，涂色刷染 8 色；挖下回到基础方块并保留染色 | G1 起 / t0–t1 |
| B03 | 框架造型 | 需要斜坡、楼梯与圆角 | `base:frame_{slope,inner_corner,outer_corner,slab,stair}`、`base:tool_hammer`、`base:scaffold` | 框架贴面取材质物理属性，锤切换朝向；脚手架让施工上下方便 | G1 / t0 |
| B04 | 蓝图复现 | 想把试做成功的结构复制到新地方 | `base:blueprint_sheet`、`base:blueprint_scanner`、`base:projection_marker`、`base:blueprint_book`、`base:ui_blueprint_layers`、`base:trophy_first_blueprint` | 扫描保存、投影显示缺料与错误层；蓝图册多张切换；首次整座完成得奖杯 | I1 起 / t1 |
| B05 | 区域建造 | 大型结构手工做太慢 | `base:area_builder_{l1,l2,l3}`、`base:measure_tape`、`base:blueprint_book`、`base:trophy_challenge_{no_area_builder,low_energy}` | 填充、清除、替换、复制、粘贴；缺料时停下并列缺口；挑战奖杯需开局报名 | I3 起 / t3–t5 |
| B06 | 门与出入 | 基地需要安全进出 | `base:door_{wood,steel}`、`base:hatch_{wood,steel}`、`base:door_sliding`、`base:door_shutter`、`base:gate_segment`、`base:door_gate_controller`、`base:lever`、`base:button`、`base:pressure_plate_{wood,steel}`、`base:door_lock`、`base:key`、`base:fence_{wood,steel}`、`base:fence_gate_{wood,steel}` | 信号开关门，大门整体开合；门内有实体则不关；锁与钥匙绑定队伍 | G1 至 I2 / t0–t2 |
| B07 | 桥与机关 | 要过沟或封路 | `base:bridge_arm`、`base:ignition_port`、`base:boardwalk_plank`、`base:rope_bridge`、`base:ladder_wood`、`base:rope_ladder`、`base:lever` | 伸缩臂每 250 毫秒放 1 格，只收回自己放出的块；绳桥、绳梯用于崖壁与洞穴 | G2 / t0–t1 |
| B08 | 走道与管线 | 厂房上方要走人下方走管线 | `base:catwalk_{iron,steel,titanium}`、`base:catwalk_rail_{iron,steel,titanium}`、`base:catwalk_ladder_{iron,steel,titanium}`、`base:catwalk_stair_{iron,steel,titanium}`、`base:strip_light`、`base:wrench` | 薄板可透视，扳手切单边护栏；灯带沿走道铺设 | I1 起 / t1–t4 |
| B09 | 光照布置 | 设备区需要稳定亮度 | `base:torch`、`base:lantern`、`base:lens`、`base:lamp_bulb`、`base:ceiling_lamp`、`base:lamp_post`、`base:floodlight`、`base:glow_block`、`base:ui_light_readout` | 准星提示此处亮度与是否会刷敌对；断电灯灭 | G0 起 / t0–t2 |
| B10 | 标线与指示 | 工厂里要一眼分清区域与故障 | `base:spray_can`、`base:paint_{color8}`、`base:decal_{line,corner,arrow,hatch}`、`base:decal_digit_{0,1,2,3,4,5,6,7,8,9}`、`base:decal_{dashed,double,hazard}`、`base:decal_symbol_{warning,power,fluid,exit}`、`base:scraper`、`base:indicator_lamp`、`base:signpost` | 贴花只贴面，刮刀清除；指示灯三态；路牌指向路标 | I1 起 / t1 |
| B11 | 展示与布置 | 想把成果摆出来 | `base:display_rack`、`base:tool_rack`、`base:notice_board`、`base:table`、`base:chair`、`base:carpet_{color8}`、`base:display_frame`、`base:armor_stand`、`base:trophy_plinth` | 展示架可被物流抽取；告示板绑定设备显示状态摘要 | G2 起 / t0 |
| B12 | 工地辅助 | 要在水边或高处施工 | `base:sponge`、`base:scaffold`、`base:lift_pad`、`base:bounce_pad`、`base:wrench` | 海绵吸水，升降台上下 32 格，弹跳垫防摔 | G1 起 / t0–t1 |

## 4. 领地、家园与防御

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| H01 | 圈地与队伍 | 联机后想保护基地并与朋友共建 | `base:ui_claim_map`、`base:claim_boundary`、`base:ui_team_panel`、`base:perm_{member,guest,other}`、`base:layer_claim`、`base:layer_team` | 圈 16 个区块起，队伍共享额度；成员、访客、其他三档权限；单人隐藏 | 联机试玩 |
| H02 | 回家与遗物 | 远行后需要回到基地，或者死亡 | `base:home_anchor`、`base:relic_chest`、`base:layer_deathpoint`、`base:compass` | 10 秒不受伤引导，冷却 10 分钟；死亡处生成遗物箱，地图记最近 3 次死亡点 | G1 / t0 |
| H03 | 基地防御 | 夜晚有敌人靠近基地 | `base:guard_turret_t1`、`base:guard_turret_t2`、`base:turret_range_overlay`、`base:mob_sensor`、`base:alarm_siren`、`base:indicator_lamp`、`base:snare_trap` | 探测器输出信号，警报器响，炮台只耗电不耗弹；缺电时告警面板提示 | G4 / t0–t2 |

## 5. 导航、探索与查找

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| N01 | 地图与路标 | 走远了怕迷路 | `base:map_chart`、`base:compass`、`base:waypoint_beacon`、`base:ui_minimap`、`base:layer_{ore,device,claim,deathpoint,cave,team}`、`base:signpost` | 只记看见过的区域；矿脉层只显示已探测到的矿床；设备层异常标红 | G1 / t0 |
| N02 | 远行 | 要去远处的区域取资源 | `base:trinket_compass_necklace`、`base:glider`、`base:rope_ladder`、`base:pack_expedition`、`base:field_bedroll`、`base:waypoint_beacon` | 项链在屏幕边缘指向最近路标，滑翔翼下落每秒 2 格 | G4 / t1–t2 |
| N03 | 查询与找物 | 不知道某物品怎么做、在哪 | `base:ui_look_info`、`base:ui_recipe_lookup`、`base:ui_process_diagram`、`base:ui_find_item`、`base:ui_search_inventory` | 按玩家状态排序的配方树与缺口；附近 16 格高亮 5 秒；副产物无去处标红 | G0 起 / I1 起 |

## 6. 战斗、掉落与守护

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| C01 | 夜间地表 | 夜晚亮度不超过 3 的地方会刷怪 | `base:mob_wanderer`、`base:mob_wanderer_{leap,ranged,pack}`、`base:mob_slinger`、`base:mob_slinger_{leap,dash,pack}`、`base:mob_crawler`、`base:mob_crawler_{leap,dash,pack}`、`base:ui_mob_info`、`base:loot_table_mob_{surface,cave}` | 点灯、持盾、挥剑；变种每种只有一个可观察能力 | G4 / t0–t3 |
| C02 | 深洞 | 下矿要穿过暗处 | `base:mob_lurker`、`base:mob_lurker_{ranged,dash,pack}`、`base:mob_burrower`、`base:mob_burrower_{leap,ranged,pack}`、`base:mob_glider`、`base:mob_glider_{ranged,dash,pack}`、`base:armor_mod_night_lens`、`base:trinket_headlamp` | 洞穴暗处才出现，不破坏方块；滑翔蝠成群飞行 | G4 / t2–t5 |
| C03 | 精英挑战 | 离基地 64 格以外遇到带词条的敌人 | `base:affix_{sturdy,swift,heavy,regen,guard,fireproof}`、`base:elite_reward_{t1,t2,t3,t4}`、`base:reward_bag_{t1,t2,t3,t4}`、`base:trophy_first_elite` | 击败掉落同级奖励袋，首次得奖杯，可在世界设置关闭 | G4 / t1–t4 |
| C04 | 守护与采集 | 想采稀有野生资源但有守护生物 | `base:fauna_snow_elk`、`base:fauna_crystal_beetle`、`base:fauna_vine_sloth`、`base:guard_link_frost_moss`、`base:guard_link_red_crystal`、`base:guard_link_resin_vine`、`base:trinket_calm_charm` | 准星事先提示后果，半径 16 格内转敌对 60 秒；安抚护符把半径减半 | G4 / t1–t2 |
| C05 | 野外动物与材料 | 缺生皮、羊毛、骨、油脂 | `base:fauna_boar`、`base:fauna_sheep`、`base:fauna_hare`、`base:hide`、`base:wool`、`base:bone`、`base:fat`、`base:chitin`、`base:membrane`、`base:antler` | 每种掉落都有非战斗工业来源，配方树检查去掉生物后可达 | G0 起 / t0–t3 |
| C06 | 工作犬 | 想有人在探索时提醒危险 | `base:fauna_work_hound`、`base:fat`、`base:ui_mob_info` | 连续 3 次喂油脂驯服，8 格内有敌对时吠叫并提示方向 | G4 后期 / t3 |

## 7. 背包与整理

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| I01 | 整理与存放 | 背包乱、容器多 | `base:ui_sort`、`base:ui_worktable_helper`、`base:ui_use_in_inventory`、`base:ui_quick_stack`、`base:ui_lock_slot`、`base:chest`、`base:warehouse`、`base:drop_collector` | 中键排序，锁槽不被动，快速存放到附近容器；掉落收集器自动汇集 | G2 起 / t0–t1 |

## 8. 任务引导、奖励与图鉴

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| Q01 | 任务推进 | 开局不知道做什么 | `base:quest_book`、`base:chapter_{g0,g1,g2,g3,g4}`、`base:chapter_{i1,i2,i3,i4,i5}`、`base:chapter_{expedition,breeding,decor}`、`base:chapter_{building,combat,navigation}`、`base:quest_task_{observe,craft,place,reach,deliver}`、`base:ui_quest_tracker` | 观察型目标，不收缴物品；追踪侧栏与方向提示；主线星标任务 | G0 |
| Q02 | 奖励袋开启 | 完成任务、精英或宝库 | `base:reward_bag_decor`、`base:loot_table_bag_{t1,t2,t3,t4}`、`base:loot_table_bag_decor`、`base:loot_group_{common,uncommon,rare}` | 权重 70、25、5，连续 9 袋未出稀有则下一袋必出；开袋只兑现已确定内容 | G1 起 / t1–t4 |
| Q03 | 工分兑换 | 缺少某种便利物品或低一阶段材料 | `base:exchange_machine`、`base:exchange_stock_{t1,t2,t3,t4}`、`base:ui_coin_balance` | 普通任务 1 分、星标 5 分，每个游戏日限购；下一阶段条目显示但不可买 | G2 / t1 |
| Q04 | 指南查阅 | 遇到不认识的机制 | `base:guide_book`、`base:guide_page_{items,machines,mechanics,hostile,regions}`、`base:guide_page_{tools,wear,building,navigation,team}`、`base:guide_widget_{item,recipe,structure,order_sample}` | 物品提示上的“?”直达，页面读取游戏数据，缺失时构建警告 | G0 |
| Q05 | 奖杯收集 | 完成里程碑或挑战 | `base:trophy_first_structure`、`base:trophy_tier_{t1,t2,t3,t4,t5,t6}`、`base:trophy_output_record`、`base:trophy_first_{elite,vault,blueprint}` | 奖杯放在底座上，显示达成时间与达成者，不提供属性加成 | G2 起 |
| Q06 | 谜题宝库 | 发现地下小房间 | `base:vault_room_{sequence,circuit}`、`base:vault_board_{sequence,circuit}`、`base:vault_room_sweep`、`base:vault_board_sweep`、`base:vault_wire_{straight,corner,tee,cross}`、`base:vault_source`、`base:vault_lamp`、`base:vault_pedestal` | 失败无惩罚，奖励台按区域阶段给对应等级奖励袋 | G2 起 |

## 9. 首版不做与纯占位

| 编号 | 条目 | 状态 | 说明 |
| --- | --- | --- | --- |
| X01 | `base:bow`、`base:arrow_{flint,bronze,steel}` | 首版不做 | 玩家远程武器设计稿未采纳 |
| X02 | `base:saw_bench`、`base:shape_{cylinder_half,arch,octagon}`、`base:micro_chisel`、`base:micro_tile` | 首版不做 | 设计稿明确首版不做，微型方块需先有存档与渲染的决策记录 |
| X03 | `base:banner_{color8}`、`base:team_banner` | 首版不做 | 装饰以地毯与展示框代替，队伍用队伍面板 |
