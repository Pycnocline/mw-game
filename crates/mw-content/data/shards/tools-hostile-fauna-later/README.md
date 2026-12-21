# tools-hostile-fauna-later 分片

瞬移幼体、震荡者、震荡粉、跃迁碎片、野猪、绵羊、野兔、工作犬、投掷者、爬行者、潜伏者、掘洞者、滑翔蝠、地表与洞穴掉落表、羊毛、骨、油脂、甲壳、翼膜，共 20 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.temper` | 态度：`neutral` 中立、`hostile` 敌对、`tameable` 可驯服 |
| `hit_damage`、`hit_effect` | 瞬移幼体：命中不伤害，只推开；`on_hit: blink_short` 受袭短距离瞬移；`attacks: [explosive]` 只攻击爆炸类生物 |
| `breaks_blocks`、`burst_effect`、`burst_damage` | 震荡者与掘洞者不破坏方块；震荡者自爆只把周围生物随机挪开，不伤害 |
| `tame_item`、`tame_feeds`、`tame_consecutive`、`needs_collar`、`needs_dog_food` | 工作犬：连续喂 3 次油脂驯服，不做项圈与犬粮 |
| `alert_radius`、`alert_shows_direction`、`attacks`、`can_die`、`down_ms`、`min_stage` | 工作犬：8 格内有敌对生物吠叫并提示方向，不攻击，不死亡只倒下 60000 毫秒；G4 后期（阶段 4）起出现 |
| `drops`、`loot_table` | 掉落物与所用掉落表；`drop_amount: few` 表示“少量” |
| `entries`、`few`、`extra_over_surface`、`reward_bag`、`reward_bag_sources` | 掉落表：地表只骨与少量生皮，洞穴加甲壳与翼膜；不含奖励袋，奖励袋只来自精英与宝库 |
| `noncombat_source` | 物品的非战斗来源名称（作物纤维纺线、骨粉压制、作物压榨、陶瓷与树脂压板、合成布） |
| `decor_and_common_crafting_only`、`mainline_required` | 甲壳只用于装饰与普通合成，不是主线必需首件 |
| `used_for` | 震荡粉：探测器、警报器灵敏度配方材料；跃迁碎片：家标记配方材料之一；翼膜：滑翔翼备用布料 |

规则见 `mw_combat::tools_hostile_fauna_later`：`temper`、`neutral_aggro`、`loot_table`、`mob_drops`、`fauna_drops`、`check_loot_table`、`blinker_attacks`、`blinker_hit`、`blink_destination`、`shock_scatter`、`compass`、`hound_bark`、`hound_hurt`、`hound_follow_step`、`hound_appears`。工作犬的喂食、倒下计时沿用已有的 `Hound`。

## 待设计 / 接线

- 配方：五条非战斗来源只有名称，输入、数量、耗时与机器都没有给出，本分片不含 `fields.recipes`。
- 数值：瞬移幼体的瞬移距离与推开格数、震荡者的自爆半径与位移格数、各掉落的数量与概率、生物的生命与攻击力、生成权重与刷新条件，都没有给出，规则以参数传入。
- 爬行者归洞穴掉落表（洞口，且掉甲壳）是本实现的归类，待确认；潜伏者与掘洞者在洞穴表里只取骨与少量生皮，是否也掉甲壳或翼膜没有给出。
- 野兔“少量生皮与骨”：只有生皮明确是少量，骨按相同口径标 `few`，待确认。
- 生皮的非战斗来源不属于本组，核对时按外部条目跳过。
- 震荡者自爆时机（死亡触发还是靠近触发）、瞬移幼体“短距离”的具体范围：没有给出。
- 工作犬的跟随距离、倒下期间是否可再被喂食：没有给出。
- 接线时需要：实体登记、模型贴图、生成与寻路、界面方向提示、`mw-play` 存档与掉落结算。
