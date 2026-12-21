# magic-life-essence-altar-later 分片

保鲜箱、便携祭坛、陶罐、区域催长装置、区域放置装置、区域整地装置、宝珠符文，以及速采、压缩、照明、催长、注水五种刻印，共 12 项，均为“提议”数值（`provisional`）。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.class` / `name` | 全部 | 登记册的类与中文名 |
| `fields.slots` / `spoils` / `reactor_auto_take` / `manual_take_only` | 保鲜箱 | 27 格；箱内物品不腐烂不变质；放入的食物不能被反应釜自动取用，需手动取出 |
| `fields.cap_ml` / `speed_ml_per_s` / `rune_slots` / `movable` | 便携祭坛 | 储量 2,000 毫升、灌注每秒 10 毫升、无符文位、可整体搬运 |
| `fields.cap_ml` / `one_liquid` / `liquids` / `made_by` | 陶罐 | 装 1,000 毫升一种液体；首件阶段暂存水与生质；手工烧成 |
| `fields.period_ms` / `cost_ml` / `plants_per_tick` / `stages_per_tick` / `pick` | 区域催长装置 | 每 10 秒随机让 1 株作物推进 1 个生长阶段，每次扣 3 毫升 |
| `fields.range` / `source` / `uses` / `on_shortage` | 区域放置装置 | 9×9×9 范围，从相邻容器取方块，按预设卡补缺，缺料暂停 |
| `fields.target` / `surplus_to` / `on_shortage` / `range_note` | 区域整地装置 | 按设定高度整平范围内地形，多余方块进容器，缺料暂停并说明；范围说明列未给 |
| `fields.account_cap_pct` / `max_effective` | 宝珠符文 | 生质账户上限每枚 +10%，至多 4 枚生效 |
| `fields.ml_per_s` / `mining_speed_pct` / `auto_off_when_short` / `hand_held` | 速采刻印 | 手持启用，每秒扣 2 毫升，采掘速度 +20%，账户不足自动关闭 |
| `fields.count` / `result` / `cost_ml` | 压缩刻印 | 点击一次把背包里 9 个同种可压缩物压成方块，每次扣 1 毫升 |
| `fields.toggle_point` / `cost_ml` | 照明刻印 | 点击放置或回收一个照明点，每次扣 1 毫升 |
| `fields.stages` / `cost_ml` | 催长刻印 | 点击作物推进 1 个生长阶段，每次扣 5 毫升 |
| `fields.toggle_source` / `cost_ml` / `blocked_in` | 注水刻印 | 点击放置或收回 1 格水源，每次扣 2 毫升，高温区内不可用 |

规则见 `mw_rites::magic_life_essence_altar_later`：`click_cost_ml`、`spend`、`spoil_advance`、`reactor_may_take`、`portable_run_ms`、`Jar`、`Grower`、`in_area`、`place_missing`、`level_column` 与 `level_fill`、`orb_rune_cap`、`Haste`、`compress`、`water_click`。

## 待设计

- 所有条目的配方、材料与耗时：说明列只有陶罐写了“手工烧成”，其余均未给，`fields.recipes` 未写，没有编造。
- 生质账户（`Account`）现在只有存入和区域装置维护的接口，没有通用扣费接口；本模块的刻印与催长装置按调用方给的毫升数扣费，接线时需要给 `Account` 补一个按毫升扣费的入口（本任务不改已有文件）。
- 区域催长装置“随机”：规则用调用方给的种子做确定性挑选，同种子同输入结果一致；作物的“生长阶段”数据、范围大小未给。
- 区域整地装置的范围、整平的方向与速度，区域放置装置的预设卡格式与放置速度：未给；规则只给 9×9×9 的偏移判断与补缺、整地的数量账。
- 保鲜箱对“变质”的具体物品范围、陶罐是否可堆叠与倒出到祭坛的速度：未给。
- 照明点、水源的具体方块与回收规则、压缩刻印“可压缩物”的清单、催长刻印可作用的作物范围：未给，规则只负责扣费与互斥判断。
- 速采刻印扣费零头按毫秒累计、账户不足时一次性清零并关闭；是否需要提示玩家的细节未给。
- 接线时需要：物品与方块登记（保鲜箱、便携祭坛、区域装置、宝珠符文为方块，刻印、陶罐为物品）、物品附加数据存刻印开关与陶罐内容、背包点击事件、作物生长阶段推进入口、高温区判断、容器邻接与存档。
