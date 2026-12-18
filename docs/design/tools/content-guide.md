# 工具与辅助 · 内容清单 · 引导、奖励与探索

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出任务书、指南页、奖励袋与掉落表、代币兑换、成就与奖杯、谜题宝库。对应篇目：`quest-guidance`、`guide-pages`、`reward-bags`、`coin-exchange`、`trophies`、`puzzle-vaults`。

**ID 约定**　`base:` 加小写下划线。奖励只能是便利物品或补短板的通用货币，不能是主线必需首件。章节、任务属于内容数据，用 `base:chapter_` 与 `base:quest_` 前缀登记，数量较多的任务本身不逐条展开。

**档位含义**　奖励袋 `t1` 至 `t4` 对应阶段级别；奖杯 `t1` 至 `t6` 对应首次达成的能级。

## 任务与指南（2 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:quest_book` | 任务书 | t0 | 从第一分钟出现，观察型目标，不收缴物品；奖励不替代必需首件 | `quest-guidance` |
| `base:guide_book` | 指南书 | t0 | 打开图文指南，页面直接读取游戏数据，物品提示上的“?”可进入 | `guide-pages` |

## 章节、指南与任务类型（数据条目）（37 条）

主线章节对应 G0 至 G4、I1 至 I5，每章 10 至 25 个任务；专题章节全部可选。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:chapter_{g0,g1,g2,g3,g4}` | 主线章节 G0 至 G4 | — | 基础沙盒阶段，关键任务带星标 | `quest-guidance` |
| `base:chapter_{i1,i2,i3,i4,i5}` | 主线章节 I1 至 I5 | — | 工业成长阶段 | `quest-guidance` |
| `base:chapter_{expedition,breeding,decor}` | 专题章节 远行/繁育/装饰 | — | 可选，不阻挡主线 | `quest-guidance` |
| `base:chapter_{building,combat,navigation}` | 专题章节 建造/战斗/导航 | — | 可选，对应蓝图与区域建造、护甲与炮台、地图与路标；完成奖励为装饰奖励袋或便利物品（补充） | `quest-guidance` |
| `base:quest_task_{observe,craft,place,reach,deliver}` | 任务类型 观察/制作/放置/抵达/交付 | — | 任务只用这五种目标类型，全部由游戏事件判定，不收缴物品，交付指交订单（补充） | `quest-guidance` |
| `base:ui_quest_tracker` | 任务追踪 | G0 | 屏幕侧栏显示最多 3 个追踪中的任务，目标处出现方向提示，可一键关闭（补充） | `quest-guidance` |
| `base:ui_coin_balance` | 工分余额 | G2 | 背包界面与兑换机显示余额与今日已兑换额度，不是物品（补充） | `coin-exchange` |
| `base:guide_page_{items,machines,mechanics,hostile,regions}` | 指南页分类 | — | 每个主线设备至少被一页关联，缺失时构建警告 | `guide-pages` |
| `base:guide_page_{tools,wear,building,navigation,team}` | 指南页分类 工具/穿戴/建造/导航/队伍 | — | 本类内容各有一类，首次获得对应物品时解锁（补充） | `guide-pages` |
| `base:guide_widget_{item,recipe,structure,order_sample}` | 指南嵌入组件 物品/配方/结构/订单示例 | — | 直接读取游戏数据，不手写数值 | `guide-pages` |

## 奖励袋与掉落表（13 条）

按玩家与袋子等级分别记发放序号与保底；常见、少见、稀有权重 70、25、5，连续 9 个同级袋未出稀有则下一个必出稀有。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:reward_bag_{t1,t2,t3,t4}` | {一/二/三/四}级奖励袋 | t1–t4 | 任务、精英与宝库奖励，开袋只兑现已确定内容 | `reward-bags` |
| `base:loot_table_bag_{t1,t2,t3,t4}` | 奖励袋掉落表 {一/二/三/四}级 | — | 三组掉落；条目必须是已注册物品，不含主线必需首件 | `reward-bags` |
| `base:loot_group_{common,uncommon,rare}` | 掉落组 常见/少见/稀有 | — | 权重 70、25、5 | `reward-bags` |
| `base:reward_bag_decor` | 装饰奖励袋 | t1 | 专题章节奖励：地毯、展示框、瓷砖外观材料、涂料等装饰物，不含任何功能性装备，不参与保底计数（补充） | `reward-bags`、`quest-guidance` |
| `base:loot_table_bag_decor` | 奖励袋掉落表 装饰 | — | 只含装饰类与涂料，条目必须是已注册物品（补充） | `reward-bags` |

## 代币兑换（5 条）

单一代币“工分”，普通任务 1、星标任务 5，保存在个人账户，不是物品。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:exchange_machine` | 兑换机 | t1 | 一级设备，不耗电；接入联网存储后可直接送入存储 | `coin-exchange` |
| `base:exchange_stock_{t1,t2,t3,t4}` | 兑换条目 {一/二/三/四}阶段 | — | 便利物品与低一阶段的通用材料，每个游戏日限购，下一阶段条目显示但不可买 | `coin-exchange` |

## 成就与奖杯（14 条）

只做里程碑与挑战两类。奖杯不提供属性加成。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:trophy_first_structure` | 首座大型结构奖杯 | — | 里程碑，底座显示达成时间（游戏日）与达成者 | `trophies` |
| `base:trophy_tier_{t1,t2,t3,t4,t5,t6}` | 首次达到 {一至六}级能级奖杯 | t1–t6 | 里程碑 | `trophies` |
| `base:trophy_output_record` | 订单产量纪录奖杯 | — | 首次订单产量超过某值 | `trophies` |
| `base:trophy_challenge_{no_area_builder,low_energy}` | 挑战奖杯 不用区域建造器/低能耗 | — | 需开局主动报名，避免事后才发现失去资格 | `trophies` |
| `base:trophy_first_{elite,vault,blueprint}` | 首次击败精英/破解宝库/复现蓝图奖杯 | — | 里程碑：对应首次击败一只精英、首次开启宝库奖励台、首次按蓝图投影完成整座结构（补充） | `trophies` |
| `base:trophy_plinth` | 奖杯底座 | t0 | 放置奖杯用，显示达成时间和达成者 | `trophies` |

## 谜题宝库（13 条）

地下小房间，题面由区域坐标与世界种子派生。失败无惩罚，奖励来自奖励袋掉落表。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:vault_room_{sequence,circuit}` | 宝库房间 序列记忆/电路连线 | — | 世界生成模板，进入一次后关闭 | `puzzle-vaults` |
| `base:vault_board_{sequence,circuit}` | 游戏板 序列记忆/电路连线 | — | 序列 4 关长度 4、6、8、10，允许失误 2 次；电路为 6×6，步数越少奖励越多 | `puzzle-vaults` |
| `base:vault_room_sweep` | 宝库房间 排查 | — | 第三种模板：5×5 地砖，翻开显示邻格危险数，标出全部危险格即通过；踩中危险格只重置，无伤害（补充） | `puzzle-vaults` |
| `base:vault_board_sweep` | 游戏板 排查 | — | 排查谜题的板面，危险格数量 4、6、8 随区域阶段增加，布局由世界种子与坐标派生（补充） | `puzzle-vaults` |
| `base:vault_pedestal` | 奖励台 | — | 按所在区域阶段选择奖励袋等级 | `puzzle-vaults` |
| `base:vault_wire_{straight,corner,tee,cross}` | 导线块 直线/转角/三通/十字 | — | 电路谜题可旋转的导线块 | `puzzle-vaults` |
| `base:vault_source` | 谜题电源 | — | 电路谜题的起点 | `puzzle-vaults` |
| `base:vault_lamp` | 谜题灯 | — | 电路谜题需全部连通的目标 | `puzzle-vaults` |

## 隐含项与交界

1. 任务正文、奖励具体配置是内容数据，不在此逐条列出；上述 ID 只登记容器与类型。
2. 奖励袋掉落表引用的便利物品来自 `content-wear.md`、`content-equipment.md` 与 `content-utility.md`（饰品、背包、少量燃料、通用材料）。
3. 奖励与兑换均需过“去掉全部奖励”的配方树可达性检查。
4. 精英敌人的奖励袋等级与宝库一致，见 `content-mobs.md`。
