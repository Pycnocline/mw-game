# 工具与辅助 · 内容清单 · 第三轮补充（装备、护甲、背包与生物）

**状态**　提案，待维护者确认。关联 Issue #205。

第三轮把每篇设计稿的参考来源逐一对照真实内容列表，核对出前三份清单漏掉的玩法后补在这里。约定与档位含义同总览 `content.md`；条目全部使用本项目自己的名称，标“补充”表示设计稿没写、需维护者逐项确认。覆盖核对结论见 `content-coverage.md`，对应循环见 `content-loops-2.md`。

## 展开轴

| 轴 | 取值 | 个数 |
| --- | --- | ---: |
| `shape2`（新增工具形状） | `mattock`、`cleaver` | 2 |

`mat`（9 种工具材料）沿用总览。

## 手持工具与回收（补充 29 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tool_mattock` | 鹤嘴锄 | t2 | 一把顶斧与锹：挖土、沙、砾与木类方块，不能挖岩石；一件工具减少换手，部件为 `base:blade_mattock_{mat}`、握柄与箍件（补充） | `modular-tools` |
| `base:tool_cleaver` | 重劈刀 | t3 | 重型近战：出手慢、单次伤害高，与剑、矛同占近战位，适合清理守护区域之外的成群敌人（补充） | `modular-tools` |
| `base:blade_{shape2}_{mat}` | {材料}{鹤嘴锄/重劈刀}刃部 | t0–t5 | 刃部 2 份材料，规则同其他刃部，共 18 条 | `modular-tools` |
| `base:pattern_{shape2}` | {鹤嘴锄/重劈刀}纸样 | t0 | 刻模台用纸样，共 2 条 | `modular-tools` |
| `base:mold_{shape2}` | {鹤嘴锄/重劈刀}铸模 | t2 | 浇铸用铸模，共 2 条（与 `base:mold_{part}` 同规则） | `modular-tools` |
| `base:tool_shard` | 工具碎片 | t1 | 在修复台“拆解”一件已损坏部件得到 1 个，同材质 4 个碎片在熔炼池得 1 份材料；让报废部件有归宿，不强制拆解（补充） | `modular-tools`、`tool-material-traits` |
| `base:pattern_chest` | 样板箱 | t1 | 只接纸样与铸模的专用箱，按部件分页并显示已有与缺失，接联网存储时供刻模台与浇铸台直接取用（补充） | `modular-tools` |
| `base:machete` | 砍刀 | t1 | 一击清除身前 3×3 的草、叶、藤，只产生这些植被的普通掉落，耐久低耗；用于开路与清理营地（补充） | `misc-gadgets` |
| `base:ui_tool_tooltip` | 工具属性提示 | G1 | 数据条目：按住功能键时逐部件显示材质、耐久、特性、可修复材料与对各类敌人的加成，纸样与铸模显示可用材料 | `modular-tools`、`tool-material-traits` |
| `base:ui_mastery_progress` | 熟练度进度条 | G2 | 数据条目：提示栏显示熟练度等级与到下一级的进度，升级时在屏幕边缘提示一次，不弹窗 | `tool-mastery` |

## 护甲与动力服（补充 13 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:armor_mod_step` | 助跳改装件 | t3 | 护甲脚部改装：行走时可直接迈上 1 格高的方块，不加跳跃高度，不影响坠落；适合工厂区贴墙行走（补充） | `modular-armor` |
| `base:suit_battery_t{3,4}` | 背包电池 三级/四级 | t3–t4 | 容量逐级提高，同时可给动力服其他部件、手持电动工具充电；与二级共用同一槽位（补充） | `powered-suit` |
| `base:suit_drill_t{3,4}` | 电钻 三级/四级 | t3–t4 | 逐级提高每秒挖掘速度与连挖范围；四级可用精准模式只取一格（补充） | `powered-suit` |
| `base:ui_drill_precise` | 电钻精准模式 | — | 数据条目：切换后电钻只采一格并保留方块原样掉落，不影响连挖；与区域建造器的清除互不替代 | `powered-suit` |
| `base:ui_suit_hover` | 推进背带悬停 | — | 数据条目：背带的悬停开关，开启后在高度限制内定高，耗电为上升的一半；电量耗尽缓降规则不变 | `powered-suit` |
| `base:suit_medkit_t4` | 急救注射器 | t4 | 动力服胸甲的附件，耗电与 1 支急救药剂立即恢复大半血量，冷却 5 分钟；药剂由生产线制造，不依赖生物掉落（补充） | `powered-suit` |
| `base:nano_vial` | 急救药剂 | t4 | 急救注射器的消耗品，工厂产出；背包内最多带 3 支（补充） | `powered-suit` |
| `base:ui_suit_status` | 动力服状态面板 | — | 数据条目：列出各部件开关、剩余电量、护盾连接状态；护盾胸甲在没有连接护盾中继时给出明确提示而非静默失效 | `powered-suit` |
| `base:trinket_antidote_ring` | 解毒戒指 | t2 | 效果类“解毒”：免疫毒性状态（毒性变种与毒性词条的持续伤害），不影响其他伤害（补充） | `accessory-slots`、`accessory-trinkets` |
| `base:ui_trinket_slot_hint` | 饰品槽适配提示 | — | 数据条目：饰品提示行显示可装入的槽类，并以颜色标明当前槽位是否适配；饰品栏打开有专门按键 | `accessory-slots` |
| `base:armor_set_bonus` | 套装加成 | — | 数据条目：同一档位护甲 4 件齐全时给一条小加成（耐久磨损降低 20%），不叠战斗数值（补充） | `modular-armor` |

## 背包（补充 6 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:pack_workbench` | 工作台背包 | t1 | 18 格并内置 3×3 手工台，打开即可合成，不能放置成箱子；适合没带远行背囊时作业（补充） | `backpacks` |
| `base:pack_linked` | 联线背包 | t4 | 在联网存储覆盖范围内可打开，直接读写仓库的一个分区；离开覆盖范围灰掉，避免全图远程存取（补充） | `backpacks` |
| `base:ui_pack_rename` | 背包命名 | — | 数据条目：给背包起名并在提示栏显示，便于多只背包分工 | `backpacks` |
| `base:ui_pack_skin` | 背包外观 | — | 数据条目：背包外观沿用染色属性 `base:tint_{color8}` 与 3 种布面花纹，不单列物品 | `backpacks` |
| `base:pack_tank_gauge` | 液罐读数 | — | 数据条目：远行背囊两个液罐的读数显示在物品栏旁，并显示软管当前模式 | `expedition-pack` |
| `base:pack_hose_mode` | 软管模式切换 | — | 数据条目：软管三种模式用滚轮切换，所选罐位记在软管上 | `expedition-pack` |

## 生物、词条与陷阱（补充 34 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:mob_blinker` | 瞬移幼体 | t2 | 中立的小型野外生物，受袭会短距离瞬移，被它攻击的目标不会受伤只会被推开；攻击爆炸类生物 | `hostile-fauna`、`neutral-anger` |
| `base:mob_shocker` | 震荡者 | t3 | 夜间野外敌对，自爆不破坏方块，只把周围生物随机挪开数格；躲开比击杀更省力 | `hostile-fauna` |
| `base:shock_powder` | 震荡粉 | t3 | 震荡者掉落，用作探测器、警报器的灵敏度配方材料 | `hostile-fauna` |
| `base:warp_shard` | 跃迁碎片 | t3 | 瞬移幼体掉落，新增用途：家标记的配方材料之一（补充） | `hostile-fauna`、`claims-and-homes` |
| `base:variant_{armored,giant,mini,brood,web,toxic,splitting,quake}` | 变种特性 披甲/巨型/迷你/育雏/结网/毒性/分裂/震地 | — | 数据条目，共 8 条：作为新特性叠在已有 6 种敌对生物的变种上，每个生物只取 1 个，不新增模型 | `mob-variants` |
| `base:variant_biome_{desert,frost}` | 地区变种 沙地/冰原 | — | 数据条目，共 2 条：在沙地与冰原按外观与特性替换基础变种，掉落表不变 | `mob-variants` |
| `base:affix_{scorch,clone,blink,stalker,bomber,repel,toxic,drain}` | 精英词条 灼烧/分身/闪现/隐匿/投弹/排斥/毒性/汲取 | — | 数据条目，共 8 条：灼烧使近身着火、分身在半血时召出 1 个弱化复制体、闪现短距离绕背、隐匿只在黑暗处半透明、投弹抛出会炸开的方块（不破坏方块）、排斥击退、毒性施加持续伤害、汲取回复自身少量血量 | `elite-mobs` |
| `base:spike_stake` | 尖桩 | t0 | 地面障碍，敌对生物踩上受少量伤害并减速；玩家与中立生物绕行不触发，可由扳手收回（补充） | `base-turrets` |
| `base:barricade` | 路障 | t1 | 木质或钢质路障，阻挡敌对生物的路径，被攻击会损坏，可以修复；与捕兽夹、守卫塔配合形成防线（补充） | `base-turrets` |
| `base:guard_turret_t3` | 三级守卫塔 | t3 | 射程 32 格，每次 16 点伤害，每次耗 800 能量，只攻击敌对生物（补充） | `base-turrets` |
| `base:turret_upgrade_{rate,range,efficiency}` | 炮台改装件 射速/射程/节能 | t3 | 各一槽：射速 +25%、射程 +8 格、耗能 −25%；每座塔最多 2 件，同种不叠加（补充） | `base-turrets` |
| `base:turret_power_expander` | 炮台供电扩展 | t2 | 贴在塔底的缓冲，缺电时多撑 20 次发射，避免夜里断续（补充） | `base-turrets` |
| `base:turret_wall` | 炮台护墙 | t2 | 围在塔周的加固墙，承受敌人攻击而不让塔受损，可被修复（补充） | `base-turrets` |
| `base:ui_turret_targets` | 炮台目标名单 | — | 数据条目：按类别勾选攻击对象（地表敌对、洞穴敌对、精英），玩家与中立生物不可勾选 | `base-turrets` |
| `base:ui_spawn_protection` | 新手保护 | — | 数据条目：新进入世界的玩家在前 10 分钟内，敌对生物不会主动盯上他，伤害仍按原规则；打出第一击即提前结束（补充） | `neutral-anger`、`night-darkness` |
| `base:ui_mob_drops` | 掉落与概率页 | — | 数据条目：生物信息中显示掉落表、概率与限定条件（如仅限某地区、仅限夜晚），首次击败后解锁 | `look-at-info` |
| `base:ui_bestiary` | 生物图鉴 | — | 数据条目：按已击败与已遇见的生物逐条记录，打开可看变种、词条与掉落；和成就并列但不发属性 | `look-at-info`、`trophies` |

## 隐含项与交界

1. 工具碎片只在“拆解”时产生，损坏的整件工具仍按修复台规则修复，不强制回收。
2. 生皮的非战斗路径之一是把生皮挂在农业与食物类已登记的晾晒架上晾干再鞣制，本类不再另登记同名方块；皮革来源仍以野外生物与养殖为主，见 `content-mobs.md`。
3. 急救药剂由生产线制造，配方在材料与化工类登记；这里只登记物品标识，并要求不依赖生物掉落。
4. 联线背包依赖物流类的联网存储，本表只登记物品。
5. 变种特性与精英词条的刷新规则归世界类，数值待评审。
6. 手持“鹤嘴锄”“重劈刀”各增加 1 类整件工具，分别归入工具的 `shape` 轴；刃部纸样与铸模沿用已有部件规则，不新增特性。

