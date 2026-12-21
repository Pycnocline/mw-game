# tools-coin-exchange-later 分片

兑换钱包切换、兑换限购与冷却、兑换搜索与收藏、兑换条目任务门槛、工分余额、兑换机、兑换条目一至四阶段，共 10 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `wallets`、`deposit_destination_choice`、`refund_destination_choice` | 钱包切换：个人与队伍两个钱包，存币与退币都可选目的钱包 |
| `limit_period`、`limit_scales_with_online_teammates`、`shows` | 限购与冷却：每个游戏日限购，上限随在线队友数缩放，显示剩余次数与重置倒计时 |
| `scale_rule`、`provisional` | 缩放公式说明里没有给出，规则暂按“基础上限乘在线人数”实现，标 `provisional: true` |
| `search_by`、`sorts`、`favorites`、`layouts` | 搜索与收藏：按名称搜索，三种排序，收藏排前，列表与图块两种显示 |
| `hidden_until_quests_done`、`shows_missing_quest` | 任务门槛：未完成指定任务时条目不出现，并显示缺哪一项 |
| `unlock_stage`、`is_item`、`shown_in`、`shows` | 工分余额：G2 起，背包界面与兑换机显示余额与今日已兑换额度，不是物品 |
| `tier`、`power_draw`、`direct_to_network_storage` | 兑换机：一级，不耗电，接入联网存储后直接送入存储 |
| `stage`、`contents`、`next_stage_visible_not_buyable` | 兑换条目：便利物品与低一阶段通用材料，每游戏日限购，下一阶段条目可见不可买 |

规则见 `mw_economy::tools_coin_exchange_later`：`Wallets`（`toggle`、`deposit`、`refund`、`buy`）、`scaled_limit`、`scaled_exchange`、`limit_view`、`reset_in_ms`、`balance_view`、`search`、`Prefs`、`missing_quests`、`gate_open`、`destination`、`stock_tier`、`stock_id`。购买结算沿用既有 `Exchange::buy`。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。兑换机的制作配方同样未给出。
- 限购上限随在线队友缩放的具体公式、封顶人数：没有给出，规则暂用“基础上限乘在线人数”。
- 各阶段条目的具体物品、单价与每日基础限额：没有给出；现有 `exchange.json` 只有样例，本分片不改它。
- 一个游戏日的毫秒数由调用方传入（`reset_in_ms`），不在本规则里写死。
- 队伍钱包的存取权限（谁能取出）与联机同步：没有给出，规则只处理余额。
- 搜索的名称取自中文名登记，由接线方构造 `Row`；收藏与显示方式的存档由接线方处理。
- 任务门槛的条目与任务 id 对应表：没有给出，规则接收任务 id 列表。
- 接线时需要：方块登记（兑换机）、界面（钱包切换、倒计时、图块视图、余额显示）、联网存储送入的接口、`mw-play` 存档。
