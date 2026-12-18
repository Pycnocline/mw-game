# 工具与辅助 · 内容清单 · 玩法循环（第三轮补充）

**状态**　提案，待维护者确认。关联 Issue #205。

接续 `content-loops.md`，把第三轮补进来的条目串成循环。表格形式与阅读方式相同，编号接着前一份往后排。

## 工具与随身

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| T09 | 报废部件回收 | 损坏的刃部修不动，堆在箱里 | `base:repair_bench`、`base:tool_shard`、`base:melt_pool`、`base:casting_table`、`base:mold_{part}` | 修复台拆解得碎片，4 个同材质碎片熔回 1 份材料，再浇铸新部件，旧部件不白费 | G2 / t1–t2 |
| T10 | 新工具形状 | 开垦与伐木两把工具换来换去 | `base:tool_mattock`、`base:blade_{shape2}_{mat}`、`base:pattern_{shape2}`、`base:mold_{shape2}`、`base:handle_{hmat}`、`base:binding_{mat}` | 鹤嘴锄一把兼顾斧与锹，换材料升级走同一套部件流程 | G2 / t2 |
| T11 | 重武器 | 夜里被成群敌人围住 | `base:tool_cleaver`、`base:blade_{shape2}_{mat}`、`base:shield_{wood,bronze,steel,titanium}`、`base:training_dummy` | 重劈刀出手慢、单次伤害高，木桩上能对比与剑的每秒伤害 | G3 / t3 |
| T12 | 整理样板 | 纸样与铸模塞满箱子 | `base:pattern_chest`、`base:carving_bench`、`base:casting_table`、`base:ui_tool_tooltip` | 样板箱按部件分页，显示缺什么；提示栏逐部件看材质与特性 | G2 / t1 |
| T13 | 熟练度反馈 | 想知道工具练到哪一级 | `base:ui_mastery_progress`、`base:ui_tool_tooltip`、`base:mastery_level_{2,3,4,5}` | 提示栏显示等级与进度，升级时边缘提示一次，不打断操作 | G2 / t2 |
| W09 | 动力服升级线 | 二级电钻挖得不够快 | `base:suit_battery_t{3,4}`、`base:suit_drill_t{3,4}`、`base:ui_drill_precise`、`base:ui_suit_status`、`base:charge_dock` | 电池容量与钻速逐级提高，四级电钻可切精准模式；状态面板看各部件电量 | I3 至 I5 / t3–t4 |
| W10 | 悬停作业 | 在高处安装与检修 | `base:suit_thruster_t3`、`base:ui_suit_hover`、`base:trophy_first_hover` | 背带悬停定高、耗电减半，首次悬停到限定高度得奖杯 | I3 / t3 |
| W11 | 战地急救 | 洞里被打得只剩一点血 | `base:suit_medkit_t4`、`base:nano_vial`、`base:suit_shield_chest_t4`、`base:trophy_shield_block` | 注射器消耗药剂立即回血，冷却 5 分钟；护盾胸甲挡下重击得奖杯 | I4 / t4 |
| W12 | 步行与清路 | 野外植被太密、台阶一格一格跳 | `base:machete`、`base:armor_mod_step`、`base:trinket_swift_belt_{1,2,3}`、`base:scaffold` | 砍刀一击清 3×3 植被，助跳改装件让靴子直接迈上 1 格，工厂区贴墙行走更顺 | G3 / t1–t3 |
| W13 | 毒性防护 | 毒性变种与词条的持续伤害 | `base:trinket_antidote_ring`、`base:variant_toxic`、`base:affix_toxic` | 戴解毒戒指免疫持续毒伤，其他伤害不变 | G4 / t2 |
| W14 | 背包分工 | 要同时带采矿、建造、远行三套东西 | `base:pack_workbench`、`base:pack_linked`、`base:ui_pack_rename`、`base:ui_pack_skin`、`base:tint_{color8}` | 工作台背包随时合成，联线背包在覆盖范围内读写仓库，起名与染色区分各包 | G3 至 I3 / t1–t4 |
| W15 | 套装与饰品提示 | 搭配 4 件护甲与 6 个饰品槽 | `base:armor_set_bonus`、`base:ui_trinket_slot_hint`、`base:armor_{slot4}` | 同档位 4 件齐全磨损降低，饰品提示显示槽位是否适配 | G3 / t2–t4 |

## 建造与装饰

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| B13 | 区域建造器升级 | 铺一大片厂房地面太慢 | `base:area_upgrade_blank`、`base:area_upgrade_rate`、`base:area_upgrade_saving`、`base:area_link`、`base:area_builder_{l1,l2,l3}` | 增速翻倍、节能减半，取料接口接仓库；每台最多 2 件 | I3 / t3–t4 |
| B14 | 搬迁与铺线 | 把一整条产线整体挪位，再接线 | `base:ui_area_mode_move`、`base:ui_area_mode_route`、`base:cable`、`base:pipe`、`base:ui_blueprint_selection` | 选区整体搬迁，原处与新处同步计入撤销；铺线模式沿路径自动转角 | I3 / t3 |
| B15 | 蓝图备料与摆放 | 拿到别人蓝图，料不够、朝向不对 | `base:ui_blueprint_transform`、`base:ui_blueprint_materials`、`base:ui_blueprint_showhide`、`base:ui_blueprint_unload`、`base:surveyor_stake` | 旋转翻转后摆放，四列材料清单交给配方查询备料；测绘桩标出选区 | G3 / t0–t1 |
| B16 | 延展杖精调 | 铺墙面时总铺到多余的面 | `base:wand_{wood,copper,steel}`、`base:ui_wand_axis_lock`、`base:ui_wand_fluid_mode`、`base:ui_wand_undo` | 锁定方向、水下选择停或穿、错铺一键撤销 | G1 / t0–t3 |
| B17 | 工业风外观 | 厂房想要金属质感 | `base:metal_block`、`base:look_metal_{plate,rivet,grate,vent,ribbed,diamond}`、`base:glow_brush`、`base:chisel` | 用雕刻刀切换金属外观，荧光刷提亮个别面，不改碰撞与物理 | G3 / t2 |
| B18 | 雅致外观 | 办公室、展厅想要石与沙的质感 | `base:marble`、`base:look_marble_{polished,brick,pillar,tile,carved}`、`base:look_sand_{smooth,brick,pillar,carved}`、`base:look_dirt_{packed,brick,tile}`、`base:look_stone_{pitted,fluted,runic,inlay}` | 几类基础建材各有多种外观，挖下后仍回到基础块 | G2 / t0–t2 |
| B19 | 框架细节 | 屋顶与护栏需要小体量 | `base:frame_layer`、`base:frame_tool`、`base:frame_overlay_{snow,vine,moss}`、`base:frame_{slope,inner_corner,outer_corner,slab,stair}` | 分层块调厚度，覆面叠雪、藤、苔，一把框架槌解决切换与拆贴面 | G2 / t0 |
| B20 | 机关门与感应 | 自动门、宝库隔墙、夜间亮灯 | `base:player_sensor`、`base:daylight_sensor`、`base:moon_sensor`、`base:clock_block`、`base:desk_bell`、`base:phase_frame`、`base:wireless_lever`、`base:ui_plate_trigger` | 感应器作触发源，定时器出脉冲，隐现框在信号时可穿过，压力板可限定触发对象 | G3 / t0–t3 |
| B21 | 门的家族 | 基地入口、车间、牢房风格不同 | `base:door_bars`、`base:door_saloon`、`base:door_airlock`、`base:door_sliding`、`base:door_lock`、`base:curtain` | 栅栏门隔开不挡视线，气密门联锁，摆门与布帘做室内隔断 | G3 / t0–t3 |
| B22 | 走道与观景 | 厂房上空要搭检修通道 | `base:catwalk_wood`、`base:catwalk_{iron,steel,titanium}`、`base:catwalk_glass`、`base:catwalk_cable`、`base:fluid_gauge` | 木、金属、玻璃三类走道逐档替换，支索提示承重，液位板挂在罐旁 | G2 / t0–t4 |
| B23 | 照明升级链 | 从火把到电动探照灯 | `base:torch`、`base:floodlight_fuel`、`base:mantle`、`base:filament`、`base:lamp_bulb`、`base:lens`、`base:floodlight`、`base:ui_floodlight_mode`、`base:fluorescent_{tube,panel}` | 燃料灯不耗电可备用；电动型有直射、窄锥、宽锥三种模式；室内换荧光灯 | G1 至 I2 / t1–t2 |
| B24 | 线索与暗号 | 想在基地或宝库留隐蔽标记 | `base:paint_uv`、`base:uv_lamp`、`base:chalk`、`base:decal_{cross4,tee,end,edge,square,lane,stripes}`、`base:decal_symbol_{no_entry,no_step}` | 粉笔画临时记号两分钟褪去，紫外涂料只在紫外灯下现形，贴花对齐自动续接 | G3 / t0–t2 |
| B25 | 展示与摆设 | 想把成果摆出来 | `base:picture_frame`、`base:map_frame`、`base:display_rack`、`base:armor_stand`、`base:trophy_plinth`、`base:trophy_plaque` | 画框挂图案或地图，地图框自动更新，奖杯铭牌记录获得者 | G2 / t0–t1 |
| B26 | 室内疗养 | 回到基地想快速恢复 | `base:heal_pad`、`base:safe`、`base:pedometer` | 疗养垫慢速回血，被攻击中断；保险箱存贵重物品，计步器累计走路数据 | I2 / t0–t3 |

## 防御、守护与生物

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| H04 | 防线升级 | 夜里敌人越来越多 | `base:guard_turret_t1`、`base:guard_turret_t2`、`base:guard_turret_t3`、`base:turret_upgrade_{rate,range,efficiency}`、`base:turret_power_expander`、`base:turret_wall`、`base:ui_turret_targets` | 三级塔射程 32 格，改装件加速射程耗能，护墙与缓冲增强，目标名单排除玩家与中立 | G4 / t1–t3 |
| H05 | 迟滞与阻拦 | 想在塔前拖住敌人 | `base:spike_stake`、`base:barricade`、`base:snare_trap`、`base:mob_sensor`、`base:alarm_siren` | 尖桩减速、路障阻路、捕兽夹定身，探测器触发警报，玩家与中立不触发陷阱 | G3 / t0–t1 |
| H06 | 领地管理 | 联机后要管出入与生成 | `base:ui_claim_flags`、`base:ui_claim_enter_title`、`base:claim_boundary`、`base:ui_team_panel`、`base:door_lock` | 领地内可禁敌对生成、设使用权限档、设是否自由加入；进入时显示队伍标题 | G3 / t0 |
| H07 | 新生物与变种 | 野外开始腻 | `base:mob_blinker`、`base:mob_shocker`、`base:shock_powder`、`base:warp_shard`、`base:variant_{armored,giant,mini,brood,web,toxic,splitting,quake}`、`base:variant_biome_{desert,frost}` | 瞬移幼体与震荡者提供“躲比打划算”的新玩法，掉落材料有明确用途 | G4 / t2–t3 |
| H08 | 精英词条扩展 | 精英遇到 6 种词条之后觉得单调 | `base:affix_{sturdy,swift,heavy,regen,guard,fireproof}`、`base:affix_{scorch,clone,blink,stalker,bomber,repel,toxic,drain}`、`base:elite_reward_{t1,t2,t3,t4}` | 词条共 14 种，一只精英最多 2 种（沿用精英篇的上限）；击败后的奖励等级随词条数提高 | G4 / t1–t4 |
| H09 | 新手保护与图鉴 | 刚进世界、不清楚敌对生物 | `base:ui_spawn_protection`、`base:ui_bestiary`、`base:ui_mob_drops`、`base:ui_mob_info` | 前 10 分钟敌对不主动盯上，击败后解锁掉落页与变种页 | G0 / — |

## 导航、整理与社交

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| N04 | 地图册与地图框 | 走出基地后地图一张张翻 | `base:atlas`、`base:map_frame`、`base:map_chart`、`base:ui_map_type`、`base:ui_map_grid`、`base:ui_map_region_name` | 打开自动翻到所在页，昼夜、等高线、洞穴三视图，区块网格辅助圈地 | G2 / t2 |
| N05 | 路标分享与管理 | 和队友约定集合点 | `base:ui_waypoint_manager`、`base:ui_waypoint_share`、`base:waypoint_beacon`、`base:ui_team_chat` | 路标按距离、维度排序，8 色标记，一段短码发给队友保存或临时作光柱 | G2 / — |
| N06 | 死亡回收 | 死在远处洞里 | `base:relic_chest`、`base:death_compass`、`base:ui_death_return`、`base:layer_deathpoint` | 遗物罗盘指向遗物箱，死亡点自动路标，没有传送，需要自己走回去 | G1 / t2 |
| N07 | 全息检视 | 站在仓库外不想一个个开箱 | `base:holo_glasses`、`base:safe`、`base:ui_look_owner`、`base:ui_look_machine`、`base:ui_look_harvest` | 全息镜只读显示容器内容，锁住的容器只显示种类；准星看到所有者与机器状态 | G3 / t3 |
| N08 | 生成与光照规划 | 想让基地周边不出怪 | `base:ui_spawn_overlay`、`base:ui_light_readout`、`base:torch`、`base:glow_block`、`base:floodlight` | 覆盖层高亮可刷怪的暗格，再用灯补到刷不出 | G1 / — |
| N09 | 地貌检视 | 规划新基地选址 | `base:relief_table`、`base:ui_map_type`、`base:ui_map_grid` | 沙盘显示已探索地形高度，可缩放；与地图联动 | G4 / t3 |
| I02 | 压缩与批量移动 | 仓库里 9 个一组的锭太占格 | `base:ui_compress_item`、`base:ui_move_hotkeys`、`base:ui_drag_distribute`、`base:ui_wheel_move`、`base:ui_grid_rotate` | 背包内压缩与解压不丢失，一键移动同类，拖拽均分，滚轮逐个移 | G0 / — |
| I03 | 整理方案与拒收 | 背包总被杂物塞满 | `base:ui_sort_profiles`、`base:ui_pack_trash_filter`、`base:ui_pack_filter`、`base:ui_lock_slot` | 每类容器一套排序，拒收名单让杂物不再拾取，物品不销毁 | G0 / — |
| I04 | 配方一键填充与用途查询 | 看到配方不知道材料放哪里 | `base:ui_recipe_overlay`、`base:ui_recipe_usage`、`base:ui_item_tags`、`base:ui_loot_lookup`、`base:ui_diagram_tier_ladder` | 点配方自动填格，反查用途，标签与燃烧时间在提示栏，档位阶梯图对照下一档 | G0 / — |
| S01 | 队友邮递 | 队友不在线，想留东西给他 | `base:mailbox`、`base:letter`、`base:ui_team_chat`、`base:ui_afk_mark` | 信件带最多 4 格附件与固定模板文字，离线也能收，挂机玩家不计入睡觉人数 | G3 / t0–t1 |
| S02 | 个人统计与清理预告 | 想知道自己做了多少事 | `base:ui_player_stats`、`base:pedometer`、`base:ui_cleanup_notice`、`base:ui_home_warmup` | 统计只读，清理前预告，回家点有短暂预热、被攻击取消 | G1 / — |

## 引导、奖励与宝库

| 编号 | 循环 | 起点 | 步骤涉及的标识 | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| Q07 | 任务类型扩展 | 只靠“合成、放置、到达”太单调 | `base:quest_task_{hunt,break,fluid,tame,interact,checkbox}`、`base:quest_optional`、`base:quest_prereq` | 击败、挖掘、提交液体、驯服、交互、自报六类任务，可选任务不拦后续 | G0 至 G4 / — |
| Q08 | 提交与观察 | 要交一批料，或证明某机器真的在工作 | `base:quest_submit_station`、`base:quest_observe_station`、`base:ui_quest_tracker` | 提交台到数自动勾选，观察台在机器首次工作后判定，不取走物品 | G1 / t0 |
| Q09 | 选择奖励与队伍共享 | 同一任务多人完成 | `base:quest_reward_{choice,unlock}`、`base:quest_party_share`、`base:ui_quest_claim_all`、`base:ui_quest_recover` | 任选一奖励先弹选择，一键领取，队伍共享只发一次，进度读不出时从队友恢复 | G1 / — |
| Q10 | 奖励袋强化与预览 | 想提高开袋的稀有率 | `base:reward_bag_boost`、`base:ui_bag_preview`、`base:reward_bag_{t1,t2,t3,t4}`、`base:ui_loot_lookup` | 强化件让低档组权重减半，每袋一次，预览显示权重与上限，保底规则不变 | G2 / t2 |
| Q11 | 兑换的限购与钱包 | 联机后兑换机被一人刷空 | `base:exchange_machine`、`base:ui_exchange_wallet`、`base:ui_exchange_cooldown`、`base:ui_exchange_search`、`base:ui_exchange_require_quest` | 个人钱包与队伍钱包切换，条目周期限购并随在线人数缩放，搜索收藏常用条目 | G2 / — |
| Q12 | 数独宝库 | 发现更大的地下谜题 | `base:vault_room_sudoku`、`base:vault_board_sudoku`、`base:vault_board_border`、`base:vault_wall`、`base:vault_ceiling`、`base:vault_floor`、`base:ui_vault_attempts` | 9×9 数独由种子生成，剩余次数显示，用完后一段时间不响应，不惩罚 | G4 / t2–t3 |
| Q13 | 隐藏通道 | 墙上有可疑的裂纹 | `base:vault_wall_cracked`、`base:vault_ceiling_cracked`、`base:vault_floor_cracked`、`base:vault_lamp_broken`、`base:uv_lamp`、`base:paint_uv` | 裂纹方块暗示通道，镐可凿开；紫外线索指向另一处 | G4 / t2 |
| Q14 | 成就树与奖杯 | 想看还差什么 | `base:ui_trophy_tree`、`base:trophy_plaque`、`base:trophy_drill_max`、`base:trophy_first_hover`、`base:trophy_shield_block` | 树状界面用三色箭头区分已完成、可解锁、未解锁；奖杯不提供属性 | G1 / — |
| Q15 | 指南查阅升级 | 要找某个机制或结构的搭法 | `base:ui_guide_search`、`base:ui_guide_history`、`base:guide_widget_scene`、`base:guide_widget_structure` | 搜索关键字，书签与历史，立体场景分层查看大型结构 | G0 / — |
