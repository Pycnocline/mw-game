# tools-misc 分片

工匠戒指、生物探测器、四种盾、荧光块、指示灯、游荡者、六项界面数据、夜视镜片、安抚护符、提灯、营火、矿灯头饰、装饰奖励袋与遗物箱，共 19 条 24 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`gear`、`combat`、`wear`、`economy`；遗物箱与部分界面数据说明列未给类别，不写 |
| `fields.refund_pct` / `fields.carry_on_ring` | 工匠戒指 1/2/3 型返还主材料 5/10/15%，余量保存在戒指上 |
| `fields.radius` / `fields.detects` / `fields.energy` | 生物探测器半径 24 格、只认敌对、不耗能量 |
| `fields.full_value` / `fields.guard_arc_deg` | 盾的满值与格挡角度（正前方左右 45 度） |
| `fields.brightness` / `fields.max_light` / `fields.light` / `fields.min_brightness` | 各光源亮度、游荡者生成的亮度上限 3、矿灯照明 8、夜视镜片画面亮度至少 8 |
| `fields.no_hostile_spawn_radius` / `fields.burn_ms` | 营火半径 8 格内敌对生物不生成，一份木柴烧 8 分钟（480000 游戏毫秒） |
| `fields.guard_radius_default` / `fields.guard_radius_with_charm` | 守护生物转敌对半径 16 格，佩戴安抚护符为 8 格 |
| `fields.options` / `fields.only_lower` / `fields.standard_night_min_*` | 夜晚亮度选项、只能调低、标准夜晚户外最低 4、洞穴最低 2 |
| `fields.gate` | 界面数据的解锁阶段（G0 至 G4、I1） |
| `fields.shows` / `fields.sneak_expands` / `fields.container_preview_kinds` | 界面显示项、潜行展开项、容器浮窗 9 种物品 |
| `fields.features` | 配方查询功能清单：按玩家状态排序、配方树、缺口、速率、书签 |
| `fields.content` / `fields.counts_for_pity` | 装饰奖励袋内容类别，不含功能性装备，不参与保底 |
| `fields.opens_for` / `fields.explosion_proof` | 遗物箱谁能开、不被爆炸破坏 |

规则见 `mw_items::tools_misc` 的 `combat`、`light`、`stash`、`ui` 四个子模块。青铜、钢、钛盾的满值 150 / 200 / 250 是说明列给出的建议值，因此这三条标 `provisional: true`，木盾 100 不标。`tier` 对数据条目与遗物箱填 0，它们没有档位。

## 待设计

- 全部配方（荧光块用荧光粉合成、盾、营火、提灯、探测器、指示灯等的用料）：Issue 没有给出任何用量，不编造，没有 `fields.recipes`。
- 盾的格挡值怎样消耗、耗尽后是否损坏、怎样恢复：未给；当前规则是格挡值先抵扣伤害，抵扣到 0 后不再格挡，不恢复。
- 提灯的亮度、手持与放置的差异，荧光块与提灯燃料：未给，只记“可放置、可手持”。
- 矿灯头饰光照的半径与是否随距离衰减：只给了“身周亮度 8”，没有写范围。
- 昏暗与漆黑两档的亮度下限：未给，`night_floor` 返回 `None`。
- 生物探测器的探测范围形状：当前按以探测器为心的球形、含边界；指示灯与警报器的接线属于接线层。
- 游荡者的血量、攻击、掉落、行为：未给；规则只覆盖生成亮度条件。
- 准星信息“潜行展开”的供电文字格式、耐久条的低耐久预警色：未给。
- 配方查询的“按玩家状态排序”“配方树”“缺口”沿用既有 `lookup::how_to_make`、`flow::FlowBook`；本分片只新增书签与速率（每游戏分钟产出，向下取整）。
- 装饰奖励袋的抽取表与条目：只给了内容类别，没有具体物品与概率。
- 遗物箱的队伍定义、箱子保留时间、与死亡不掉落的关系：未给；规则只管谁能开。
- 夜视镜片与夜视头饰同时存在是否叠加：当前都只把亮度抬到至少 8，不叠加。
