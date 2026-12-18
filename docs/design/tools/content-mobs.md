# 工具与辅助 · 内容清单 · 生物、精英与基地防御

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出新生物、敌人变种、精英词条、守护机制、基地炮台与生物掉落。对应篇目：`hostile-fauna`、`mob-variants`、`elite-mobs`、`neutral-anger`、`base-turrets`、`night-darkness`。

**ID 约定**　`base:` 加小写下划线。野外动物前缀 `fauna_`，敌对生物前缀 `mob_`，变种为 `实体_能力`。每种生物还有一个生成物条目，规则为 `base:spawn_` 加实体名（不含前缀），只在创造与调试用，按规则派生，不逐条列出。

**档位含义**　生物的档位是出没区域所属阶段，不是供电等级。守卫塔的档位是设备能级。

## 野外与可驯服生物（7 条）

中立动物提供早期材料，掉落都必须有非战斗工业来源。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:fauna_boar` | 野猪 | t0 | 中立，掉落生皮与油脂 | `hostile-fauna` |
| `base:fauna_sheep` | 绵羊 | t0 | 中立，掉落羊毛 | `hostile-fauna` |
| `base:fauna_hare` | 野兔 | t0 | 中立，掉落少量生皮与骨 | `hostile-fauna` |
| `base:fauna_snow_elk` | 雪原驼鹿 | t1 | 中立，守护霜苔丛（守护生物） | `neutral-anger` |
| `base:fauna_crystal_beetle` | 晶甲虫 | t2 | 中立，守护红晶簇（守护生物） | `neutral-anger` |
| `base:fauna_vine_sloth` | 藤树懒 | t2 | 中立，守护树脂藤（守护生物） | `neutral-anger` |
| `base:fauna_work_hound` | 工作犬 | t3 | 可驯服，跟随玩家，警示附近敌人；G4 后期出现；驯服方式为连续 3 次喂油脂，不另做项圈与犬粮；8 格内有敌对生物时吠叫并在界面上提示方向，不攻击，不会死亡只会倒下 60 秒 | `hostile-fauna` |

## 敌对生物与变种（24 条）

每种敌人最多 3 个变种，每个只有一个可观察的能力（跳跃、远程、加速、群体），外观有明显标识。不偷物品、不破坏方块。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:mob_wanderer` | 游荡者 | t0 | 夜晚地表近战，亮度不超过 3 时生成 | `hostile-fauna`、`night-darkness` |
| `base:mob_slinger` | 投掷者 | t1 | 地表远程，投掷石块 | `hostile-fauna` |
| `base:mob_crawler` | 爬行者 | t1 | 洞口与森林，速度中等的小型近战 | `hostile-fauna` |
| `base:mob_lurker` | 潜伏者 | t2 | 洞穴深处伏击型近战 | `hostile-fauna` |
| `base:mob_burrower` | 掘洞者 | t2 | 洞穴深处，只在暗处出现，不破坏方块 | `hostile-fauna` |
| `base:mob_glider` | 滑翔蝠 | t3 | 深洞飞行敌人，群居 | `hostile-fauna` |
| `base:mob_wanderer_{leap,ranged,pack}` | 游荡者变种 跳跃/远程/群体 | t0–t2 | 按区域群系配置 | `mob-variants` |
| `base:mob_slinger_{leap,dash,pack}` | 投掷者变种 跳跃/加速/群体 | t1–t3 | 按区域群系配置 | `mob-variants` |
| `base:mob_crawler_{leap,dash,pack}` | 爬行者变种 跳跃/加速/群体 | t1–t3 | 按区域群系配置 | `mob-variants` |
| `base:mob_lurker_{ranged,dash,pack}` | 潜伏者变种 远程/加速/群体 | t2–t4 | 按区域群系配置 | `mob-variants` |
| `base:mob_burrower_{leap,ranged,pack}` | 掘洞者变种 跳跃/远程/群体 | t2–t4 | 按区域群系配置 | `mob-variants` |
| `base:mob_glider_{ranged,dash,pack}` | 滑翔蝠变种 远程/加速/群体 | t3–t5 | 按区域群系配置 | `mob-variants` |

## 精英词条、守护与掉落表（数据条目）（16 条）

精英只在距领地或设备 64 格以外生成，每个敌对生物 2% 概率，1 至 2 个词条，可在世界设置关闭。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:affix_{sturdy,swift,heavy,regen,guard,fireproof}` | 词条 坚固/迅捷/重击/再生/护卫/耐火 | — | 血量 ×2 / 移速 +30% / 伤害 +50% / 每秒回 1 点 / 召唤 2 个普通同类 / 免疫火焰 | `elite-mobs` |
| `base:elite_reward_{t1,t2,t3,t4}` | 精英奖励等级 {一至四} | t1–t4 | 精英掉落一个同级奖励袋 | `elite-mobs` |
| `base:loot_table_mob_{surface,cave}` | 敌对生物掉落表 地表/洞穴 | — | 地表只掉骨与少量生皮，洞穴加甲壳或翼膜；条目均有非战斗来源；不含奖励袋，奖励袋只来自精英与宝库（补充） | `hostile-fauna`、`elite-mobs` |
| `base:guard_link_frost_moss` | 守护关系 霜苔丛 ← 雪原驼鹿 | — | 挖 base:specialty_frost_moss 时半径 16 格内守护生物转为敌对 60 秒，准星事先提示 | `neutral-anger` |
| `base:guard_link_red_crystal` | 守护关系 红晶簇 ← 晶甲虫 | — | 挖 base:specialty_red_crystal 同上 | `neutral-anger` |
| `base:guard_link_resin_vine` | 守护关系 树脂藤 ← 藤树懒 | — | 挖 base:specialty_resin_vine 同上，无爆炸反应 | `neutral-anger` |

## 基地防御与陷阱（6 条）

只攻击敌对生物，不攻击玩家，不用弹药只耗电，缺电时暂停并在告警面板提示。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:guard_turret_t1` | 守卫塔 | t1 | 射程 16 格，每秒 1 次，每次 6 点伤害，每次耗 200 能量 | `base-turrets` |
| `base:guard_turret_t2` | 二级守卫塔 | t2 | 射程 24 格，每次 10 点伤害，每次耗 400 能量 | `base-turrets` |
| `base:turret_range_overlay` | 射程投影 | — | 放置时显示射程的地面投影（数据条目） | `base-turrets` |
| `base:mob_sensor` | 生物探测器 | t1 | 24 格内出现敌对生物时输出信号，只认敌对不认玩家与中立，可接指示灯与警报器；不耗能量，信号持续到敌人离开（补充） | `base-turrets`、`night-darkness` |
| `base:alarm_siren` | 警报器 | t1 | 收到信号发出响声与屏幕提示，范围 32 格；不影响生物行为（补充） | `base-turrets` |
| `base:snare_trap` | 捕兽夹 | t0 | 地面陷阱，敌对生物踩上受 4 点伤害并定身 3 秒，之后需用扳手重新张开；玩家与中立生物不触发（补充） | `base-turrets` |

## 生物掉落物与掉落表（7 条）

每种掉落都有非战斗工业来源，配方树增加“去掉所有生物掉落”的可达性检查。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:hide` | 生皮 | t0 | 来自野猪、野兔；非战斗来源：合成皮工艺 | `hostile-fauna` |
| `base:wool` | 羊毛 | t0 | 来自绵羊；非战斗来源：作物纤维纺线 | `hostile-fauna` |
| `base:bone` | 骨 | t0 | 来自野兔与敌对生物；非战斗来源：骨粉压制 | `hostile-fauna` |
| `base:fat` | 油脂 | t0 | 来自野猪；非战斗来源：作物压榨 | `hostile-fauna` |
| `base:chitin` | 甲壳 | t2 | 来自晶甲虫与爬行者；非战斗来源：陶瓷与树脂压板；只用于装饰与普通合成，不是任何主线必需首件（补充） | `hostile-fauna` |
| `base:membrane` | 翼膜 | t3 | 来自滑翔蝠；非战斗来源：合成布；用于滑翔翼的备用布料（补充） | `hostile-fauna`、`utility-blocks` |
| `base:antler` | 鹿角 | t1 | 来自雪原驼鹿（每个游戏日换角时在地上留下一对，不杀也能拾到）；非战斗来源：骨粉压制；装饰与工具握柄的骨材料替代（补充） | `neutral-anger` |

## 隐含项与交界

1. 守卫塔的铜线圈、控制板属于工业部件，镜片见 `content-building.md`。
2. 守护方块沿用已登记的 `base:specialty_frost_moss`、`base:specialty_red_crystal`、`base:specialty_resin_vine`，这些方块本身归世界与矿床类。
3. 夜视与照明的规则见 `content-utility.md` 与 `content-building.md`。
4. 敌人和变种的外观与数值留给内容实现，这里只登记标识。
