# 工具与辅助 · 内容清单 · 第三轮补充（引导、查询、导航与社交）

**状态**　提案，待维护者确认。关联 Issue #205。

约定同 `content-extra-gear.md`。本文件补充任务类型与奖励类型、奖励袋与兑换的查询界面、宝库建材与新游戏、指南与配方查询的交互项、地图与路标、背包整理的批量操作、领地与社交。

## 任务、奖励与兑换（补充 26 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:quest_task_{hunt,break,fluid,tame,interact,checkbox}` | 任务类型 击败/挖掘/液体提交/驯服/交互/自报 | — | 数据条目，共 6 条：击败指定生物若干只、挖掘指定方块若干块、向提交台提交液体、驯服指定生物、对指定物品或生物使用一次、需玩家点击确认的自报任务 | `quest-guidance` |
| `base:quest_optional` | 可选任务标记 | — | 数据条目：标为可选的任务不拦后续任务，只给额外奖励 | `quest-guidance` |
| `base:quest_prereq` | 任务前置关系 | — | 数据条目：任务之间的先后与“任一满足 / 全部满足”两种前置，可被指南页读取 | `quest-guidance` |
| `base:quest_reward_{choice,unlock}` | 奖励类型 任选一/配方解锁 | — | 数据条目，共 2 条：多项里选一项，或解锁一条配方 | `quest-guidance` |
| `base:quest_party_share` | 队伍共享奖励 | — | 数据条目：队伍成员完成同一任务时，奖励只发放一次，选项里可改为每人一份 | `quest-guidance` |
| `base:quest_submit_station` | 提交台 | t0 | 世界中的方块，统一提交物品与液体，到数后自动勾选；不会吞掉没要求的物品（补充） | `quest-guidance` |
| `base:quest_observe_station` | 观察台 | t0 | 世界中的方块，放在目标机器旁，机器首次工作后算作“观察”完成，不取走物品（补充） | `quest-guidance` |
| `base:ui_quest_claim_all` | 一键领取 | — | 数据条目：一次领取全部已完成任务的奖励；含任选一奖励的任务先弹选择 | `quest-guidance` |
| `base:ui_quest_recover` | 任务进度恢复 | — | 数据条目：任务进度存档读不出时，从队友的存档里恢复已完成项，奖励记为已领取 | `quest-guidance` |
| `base:reward_bag_boost` | 奖励袋强化件 | t2 | 与一级奖励袋合成，使低档掉落组的权重减半；每个袋最多强化一次，开出的仍受保底规则约束 | `reward-bags` |
| `base:ui_bag_preview` | 奖励袋预览 | — | 数据条目：显示每个掉落组的权重、数量范围与上限，查询不推进随机序列 | `reward-bags` |
| `base:ui_exchange_wallet` | 兑换钱包切换 | — | 数据条目：个人钱包与队伍钱包切换，退币与存币都可选目的地 | `coin-exchange` |
| `base:ui_exchange_cooldown` | 兑换限购与冷却 | — | 数据条目：每个条目有周期限购，上限随在线队友数缩放，显示剩余次数与重置倒计时 | `coin-exchange` |
| `base:ui_exchange_search` | 兑换搜索与收藏 | — | 数据条目：按名称搜索、排序、收藏常用条目，可切换列表与图块两种显示 | `coin-exchange` |
| `base:ui_exchange_require_quest` | 兑换条目任务门槛 | — | 数据条目：某些条目需要完成指定任务才出现，缺少时显示缺哪一项 | `coin-exchange`、`quest-guidance` |
| `base:trophy_plaque` | 奖杯铭牌 | t0 | 奖杯底座上的铭牌，记录获得者与获得时间，联机显示所有者 | `trophies` |
| `base:ui_trophy_tree` | 成就树界面 | — | 数据条目：成就以树状排列，箭头用三种颜色标出“已完成 / 可解锁 / 未解锁”，可滚动与缩放 | `trophies` |
| `base:trophy_drill_max` | 电钻满级奖杯 | t4 | 把电钻升到最高级时发放，不提供属性 | `trophies`、`powered-suit` |
| `base:trophy_first_hover` | 首次悬停奖杯 | t3 | 第一次用推进背带悬停到限定高度时发放 | `trophies`、`powered-suit` |
| `base:trophy_shield_block` | 护盾挡下奖杯 | t4 | 护盾胸甲挡下一次重击时发放；不提供属性 | `trophies`、`powered-suit` |

## 宝库与谜题（补充 11 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:vault_room_sudoku` | 宝库房间 数独 | — | 数据条目：第三种房间，9×9 数独，预填值由种子决定，需要唯一解 | `puzzle-vaults` |
| `base:vault_board_sudoku` | 游戏板 数独 | — | 数据条目：游戏板方块，右键加一、潜行右键减一，提交后验证 | `puzzle-vaults` |
| `base:vault_wall` | 宝库墙 | t0 | 宝库专用墙，敌对生物不能在其上生成 | `puzzle-vaults` |
| `base:vault_ceiling` | 宝库顶 | t0 | 宝库专用顶板，同墙规则 | `puzzle-vaults` |
| `base:vault_floor` | 宝库地面 | t0 | 宝库专用地面，同墙规则 | `puzzle-vaults` |
| `base:vault_wall_cracked` | 裂纹宝库墙 | t0 | 外观提示隐藏通道，用镐可凿开，凿开后不可复原 | `puzzle-vaults` |
| `base:vault_ceiling_cracked` | 裂纹宝库顶 | t0 | 同上，位于顶板 | `puzzle-vaults` |
| `base:vault_floor_cracked` | 裂纹宝库地面 | t0 | 同上，位于地面 | `puzzle-vaults` |
| `base:vault_lamp_broken` | 破损谜题灯 | t0 | 谜题灯的损坏外观，作线索与装饰，不发光 | `puzzle-vaults` |
| `base:vault_board_border` | 游戏板边框 | t0 | 围住游戏板，使板面不被误踩；失败后板面重置 | `puzzle-vaults` |
| `base:ui_vault_attempts` | 剩余尝试次数 | — | 数据条目：游戏板上方显示剩余尝试次数；用完后房间一段时间不响应，不惩罚 | `puzzle-vaults` |

## 查询、导航与整理（补充 31 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:ui_guide_search` | 指南搜索 | — | 数据条目：在全部指南页中按关键字搜索，结果带摘要与所在章节 | `guide-pages` |
| `base:ui_guide_history` | 指南历史与书签 | — | 数据条目：返回上一页、浏览历史与书签，书签随存档保存 | `guide-pages` |
| `base:guide_widget_scene` | 指南控件 立体场景 | — | 数据条目：可旋转的三维场景，带分层滑块与标注，用来展示大型结构的搭法 | `guide-pages` |
| `base:ui_recipe_overlay` | 配方一键填充 | — | 数据条目：点击配方把背包里的材料填进合成格，缺料的格显示红框 | `recipe-lookup` |
| `base:ui_recipe_usage` | 用途查询 | — | 数据条目：反查一个物品参与哪些配方，按已解锁状态排序 | `recipe-lookup` |
| `base:ui_item_tags` | 物品标签与燃烧时间 | — | 数据条目：提示栏显示物品所属的通用标签与燃烧时长 | `recipe-lookup` |
| `base:ui_loot_lookup` | 掉落查询 | — | 数据条目：按生物、宝库、奖励袋查看掉落与概率，只读 | `recipe-lookup`、`reward-bags` |
| `base:ui_diagram_tier_ladder` | 档位阶梯图 | — | 数据条目：流程图的一种，按档位列出主要产线、电力与存储，用来对照下一档要求 | `process-diagrams` |
| `base:ui_look_harvest` | 挖掘需求 | — | 数据条目：准星信息显示所需工具类别与档位，以及当前手持是否合格 | `look-at-info` |
| `base:ui_look_machine` | 机器状态 | — | 数据条目：准星信息显示机器进度、能量、输入输出面，缺原料时显示缺什么 | `look-at-info` |
| `base:ui_look_growth` | 成长进度 | — | 数据条目：准星信息显示植物成长阶段与剩余时间 | `look-at-info` |
| `base:ui_look_owner` | 所有者与锁 | — | 数据条目：准星信息显示容器与门的所有者、锁状态与可用权限 | `look-at-info`、`claims-and-homes` |
| `base:ui_look_layout` | 准星信息位置 | — | 数据条目：可拖动准星信息框并调整缩放，保存在本地 | `look-at-info` |
| `base:holo_glasses` | 全息镜 | t3 | 戴上后看向容器就在空中显示其内容，只读，不会开箱；对已上锁的容器只显示物品种类（补充） | `look-at-info` |
| `base:ui_spawn_overlay` | 生成区域覆盖层 | — | 数据条目：用颜色标出光照不足、敌对生物可能生成的地面格，配合夜晚照明规划 | `night-darkness` |
| `base:ui_map_type` | 地图视图切换 | — | 数据条目：昼、夜、等高线、洞穴四种底图视图 | `map-waypoints` |
| `base:ui_map_grid` | 地图区块网格 | — | 数据条目：叠加区块边界网格，用于圈地与领地规划 | `map-waypoints`、`claims-and-homes` |
| `base:ui_map_region_name` | 区域名显示 | — | 数据条目：地图与屏幕角落显示所在区域名与档位提示 | `map-waypoints` |
| `base:ui_waypoint_manager` | 路标管理 | — | 数据条目：路标按距离、名称、维度排序，可启停、改色（8 色）、改图标，死亡点自动生成并可清除 | `map-waypoints` |
| `base:ui_waypoint_share` | 路标分享 | — | 数据条目：把路标发给队友，对方可保存或临时作为光柱，格式为一段可复制的短码 | `map-waypoints` |
| `base:atlas` | 地图册 | t2 | 收纳多张地图，打开自动翻到所在位置，可手动缩放与居中；联机时可共享给队伍 | `map-waypoints`、`display-furniture` |
| `base:death_compass` | 遗物罗盘 | t2 | 指针指向最近一次遗物箱，没有遗物箱时指向家标记；不显示距离（补充） | `map-waypoints`、`claims-and-homes` |
| `base:relief_table` | 地貌沙盘 | t3 | 把已探索区域的地形高度显示为立体沙盘，可缩放，只显示探索过的部分（补充） | `map-waypoints` |
| `base:ui_sort_profiles` | 整理方案 | — | 数据条目：保存多套排序规则，按容器类型自动选用，可单独设置每个容器 | `inventory-sorting` |
| `base:ui_move_hotkeys` | 批量移动键 | — | 数据条目：一键把同类全部、全部或一个移到另一处，也可丢出；热键可自定义 | `inventory-sorting` |
| `base:ui_compress_item` | 压缩与解压 | — | 数据条目：背包里把 9 个同类锭压成块或反向解开，按配方的逆过程进行，不丢失 | `inventory-sorting` |
| `base:ui_grid_rotate` | 合成格旋转 | — | 数据条目：旋转合成格内的摆放，便于对称配方 | `inventory-sorting` |
| `base:ui_drag_distribute` | 拖拽均分 | — | 数据条目：右键拖过多个格子均分，左键拖过同类物品合并拾取 | `inventory-sorting` |
| `base:ui_wheel_move` | 滚轮移动 | — | 数据条目：悬停物品滚动滚轮，一个一个移到另一边 | `inventory-sorting` |
| `base:ui_pack_trash_filter` | 拒收过滤 | — | 数据条目：背包满时，被列入名单的物品不会再拾取，留在原地，不销毁 | `backpacks`、`inventory-sorting` |
| `base:ui_find_block` | 附近查找方块 | — | 数据条目：和查找物品并列，按方块名称在半径内高亮 | `find-item` |

## 领地与社交（补充 10 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:ui_team_chat` | 队伍聊天 | — | 数据条目：队伍成员间的独立频道，系统消息与路标分享在此显示 | `claims-and-homes` |
| `base:mailbox` | 邮箱 | t1 | 放在领地内的方块，收下队友寄来的信件；离线时也能收，打开后一次性取出（补充） | `claims-and-homes` |
| `base:letter` | 信件 | t0 | 写给队友的信，带最多 4 格物品附件与一段固定文字模板，不开放自由文字 | `claims-and-homes` |
| `base:ui_afk_mark` | 挂机标记 | — | 数据条目：长时间没有操作的玩家被标记，“多数人睡觉”计数时不算他 | `claims-and-homes`、`field-bedroll` |
| `base:ui_claim_enter_title` | 进入领地提示 | — | 数据条目：进入领地时显示队伍名与颜色标题，可由队伍自定义 | `claims-and-homes` |
| `base:ui_claim_flags` | 领地选项 | — | 数据条目：领地内禁止敌对生成、使用物品所需权限档、是否自由加入三项开关 | `claims-and-homes` |
| `base:ui_player_stats` | 个人统计 | — | 数据条目：游玩时间、走过的距离、击败的各类生物数量、建造的方块数；只读，随存档保存 | `claims-and-homes`、`trophies` |
| `base:ui_cleanup_notice` | 掉落物清理预告 | — | 数据条目：地面零散掉落物过多时提前 30 秒预告清理，清理对象不含玩家刚丢下的物品与遗物箱内容 | `claims-and-homes` |
| `base:ui_death_return` | 返回死亡点 | — | 数据条目：死亡后可看到遗物箱位置并设一次性路标，不提供传送 | `claims-and-homes`、`map-waypoints` |
| `base:ui_home_warmup` | 回家点预热 | — | 数据条目：回家传送前有短暂预热倒计时，被攻击时取消，并显示剩余秒数 | `claims-and-homes` |

## 隐含项与交界

1. 提交台与观察台只负责任务判定，不提供配方；任务奖励仍不得发放主线必需首件。
2. 邮箱与信件只做队友之间投递，不是玩家交易系统；自由文字首版不做，信件文字用固定模板。
3. 掉落物清理预告需要世界类确认清理规则，这里只登记界面项。
4. 全息镜只读，不绕过领地与门锁权限。
5. 新手保护与挂机标记的数值待评审。

