# tools-neutral-anger-later 分片

新手保护、三种中立守护生物、三条守护关系与鹿角，共 8 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `combat` |
| `fields.duration_ms` / `fields.hostile_targeting` / `fields.damage_rules_changed` / `fields.ends_on_first_strike` | 新手保护：前 10 分钟（600000 毫秒）敌对生物不主动盯上玩家，伤害仍按原规则，玩家打出第一击即提前结束 |
| `fields.temperament` / `fields.role` / `fields.guards` | 守护生物为中立，守护对应的特产方块 |
| `fields.block` / `fields.creature` / `fields.radius` / `fields.hostile_ms` / `fields.crosshair_warning` | 守护关系：挖该方块时半径 16 格内的守护生物转为敌对 60000 毫秒，准星事先提示；与 `crates/mw-combat/data/mobs.json` 的 `guard_links` 一致 |
| `fields.explosion` | 藤树懒的守护关系明确无爆炸反应；另两条未写，不出现此字段 |
| `fields.source` / `fields.shed_pairs_per_game_day` / `fields.requires_kill` | 鹿角来自雪原驼鹿，每个游戏日换角留下一对，不杀也能拾到 |
| `fields.noncombat_sources` / `fields.replaces_bone_in` | 鹿角的非战斗来源为骨粉压制；在装饰与工具握柄中可替代骨材料 |

规则见 `mw_combat::tools_neutral_anger_later`：新手保护计时、守护生物登记与准星提示、鹿角换角数量与骨材料替代。守护关系的转敌对判定沿用既有 `AngerBoard`。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。数据条目的 `tier` 填 0，它们没有档位。

## 待设计

- 三种守护生物的生命、攻击、移动与刷新规则：Issue 只给档位与守护关系，未给数值，不编造。
- 红晶簇与霜苔丛的爆炸反应：说明列只写藤树懒“无爆炸反应”，另两种是否有爆炸、威力多大待确认。
- 骨粉压制鹿角的配方（输入数量、耗时、机器）：只给来源名，没有数值，因此没有 `fields.recipes`。
- 游戏日长度与换角时刻：规则按调用方给的日序号累计，不带日历常量。
- 新手保护期间已锁定玩家的敌对生物是否放弃目标：说明列只写“不会主动盯上”，规则只给 `hostile_may_target`。
- 玩家掉线再进入是否重新计时：未给出，规则只按首次进入时刻计时。

## 接线时需要的东西

- 生物实体、模型与贴图，鹿角物品登记与掉落，准星提示的界面。
- 新手保护状态与首次进入时刻需随玩家存档保存，本模块没有存档格式。
