# tools-reward-bags-later 分片

一至四级奖励袋与掉落表、三个掉落组及权重、强化件、装饰掉落表与奖励袋预览，共 14 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `economy` |
| `fields.combine_with` / `fields.max_boosts_per_bag` / `fields.halves_groups` / `fields.weight_divisor` / `fields.pity_still_applies` | 强化件与一级奖励袋合成，每个袋最多强化一次，低档掉落组权重除以 2，开出的仍受保底约束 |
| `fields.shows` / `fields.advances_rng` | 预览显示权重、数量范围与保底，查询不推进随机序列 |
| `fields.bag_tier` / `fields.sources` / `fields.open_rolls` | 奖励袋的等级、来源（任务、精英、宝库）；开袋只兑现已确定内容，不再抽签 |
| `fields.groups` / `fields.registered_items_only` / `fields.mainline_firsts` | 掉落表三组，条目必须是已注册物品，不含主线必需首件 |
| `fields.key` / `fields.index` / `fields.weight` | 掉落组键名、在 `BagTable::groups` 里的下标、权重 70、25、5 |
| `fields.contains` | 装饰掉落表只含装饰类与涂料 |

规则见 `mw_economy::tools_reward_bags_later`：掉落组与权重、按权重抽组（含保底）、强化记录、一至四级与装饰表的校验、只读预览。
`base:reward_bag_boost` 标 `provisional: true`：说明列只写“低档掉落组的权重减半”，没有说是哪几组，规则暂按只减半最低一档（常见 70 变 35）。
其余条目的 `tier` 对数据条目填 0；没有别的“暂定”或“提议”条目。

## 待设计

- 强化件作用于哪几个低档组：暂定只含常见组；若含少见组，25 减半不是整数，需先定取整方式。
- 强化合成的配方（输出是新物品还是同一袋带标记、耗时、机器）：未给出，因此没有 `fields.recipes`，规则只记录“某个袋已强化”。
- 减半后各组权重不再合计 100：规则按权重比例重新分档（35、25、5 共 65），这是对“权重”的直接解读，待确认。
- 预览里的“上限”：说明列写“权重、数量范围与上限”，规则给出组内最少与最多数量和保底周期（每 10 个袋必出一次稀有）；若“上限”另有所指（如单次开袋物品数）待确认。
- 各级掉落表里的具体物品、数量与权重：Issue 未给；既有 `data/bags.json` 只有一二级的占位表，本分片不改它。
- 装饰类与涂料的判定来源（登记册分类）：规则只接收判定函数。
- 奖励袋的合成、交易与堆叠、精英与宝库的发放点：属各来源的接线。

## 接线时需要的东西

- 物品登记、贴图模型与界面（预览面板、强化合成界面）。
- 强化记录 `BoostLedger` 没有存档编码，接线时需随奖励袋账本一起保存。
- 发放时用 `pick_group` 的结果取代 `Issuer::issue_with` 内部固定权重，需要宿主接线；本模块不改既有发放。
