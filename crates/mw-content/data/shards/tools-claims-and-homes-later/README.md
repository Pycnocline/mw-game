# tools-claims-and-homes-later 分片

门锁、钥匙、队伍聊天、邮箱、信件、挂机标记、进入领地提示、领地选项、个人统计、清理预告、返回死亡点、回家预热、家标记、领地界碑、三档权限、圈地界面、队伍面板，共 19 个 id（`perm_{member,guest,other}` 展开为 3 个）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `door_lock.fields.binds`、`works_outside_claim`、`immune_to`、`removed_by` | 绑定设置者与其队伍；不在领地内也生效；爆炸与挖掘不受影响；只有所有者用扳手拆 |
| `key.fields.pairs_with`、`copy_at`、`reset_at_lock_voids_old` | 一钥一锁，工作台复制，门锁处重置作废旧钥匙 |
| `mailbox.fields.placed_in_claim`、`receives_while_offline`、`take_all_once_on_open` | 放在领地内，离线可收，打开后一次取空 |
| `letter.fields.attachment_slots`、`fixed_text_template`、`free_text` | 附件 4 格，固定文字模板，无自由文字 |
| `home_anchor.fields.per_player_limit`、`warmup_secs`、`cooldown_secs` | 每人 1 个，引导 10 秒，冷却 600 秒，受伤取消 |
| `ui_home_warmup.fields.warmup_secs` | 与家标记一致的 10 秒倒计时，显示剩余秒数 |
| `ui_cleanup_notice.fields.notice_secs`、`excludes` | 提前 30 秒预告；不清玩家刚丢下的物品与遗物箱内容 |
| `claim_boundary.fields.base_quota_chunks`、`quota_shared_by_team` | 基础 16 区块，队伍共享；被圈区域内不能放他人的界碑 |
| `perm_*.fields.tier`、`allows` | 成员全部；访客开门与公共终端；其他只能看 |
| `ui_claim_map`、`ui_team_panel` 的 `grade` | 界面档位 G4；圈地界面单人游戏隐藏 |
| 其余 `ui_*` 条目 | 数据条目，字段只复述 Issue 说明列 |

规则见 `mw_claims::tools_claims_and_homes_later`：`DoorLock`、`Key`、`Harm`、`Letter`、`Mailbox`、`HomeAnchors`、`TeamChat`、`AfkTracker`、`EnterTitles`、`claim_cell`、`team_panel`、`Cleanup`、`DeathReturn`、`PlayerStats`、`perm_actions`。权限与领地判断复用已有 `Registry`，回家时钟复用 `Homes`。

## 待设计 / 接线

- 所有条目的配方：没有给出，本分片不含 `fields.recipes`；钥匙“工作台复制”的耗材与耗时也没有给出。
- 门锁“成员身份”：规则按“与设置者同队伍”判断，`Registry` 没有公开权限档读取，访客是否算成员待确认。所有者离队后锁是否改绑：未定。
- 门锁换所有者、批量拆锁、锁在被拆时钥匙的处理：没有给出。
- 信件：模板的个数与文字内容、邮箱容量上限、收信人不在线时信件保留多久：没有给出，规则以模板编号和不限容量实现。一个玩家可有几个邮箱：没有给出，规则按每个邮箱属于一人，数量由接线方限制。
- 家标记：被拆除后 `Homes` 里的旧家位置不能清除，规则用“无家标记不能回家”挡住；重新放置前的替换（拆旧放新）按“先拆后放”实现，未给出可直接替换。
- 挂机标记：空闲多久算挂机、“多数”是否严格过半：没有给出，规则阈值由调用方传入，“多数”取严格大于一半。
- 清理预告：“过多”的数量线与“刚丢下”的保护时长没有给出，规则由调用方传入；预告 30 秒是固定值。
- 进入提示：颜色取值范围、标题长度上限、谁能修改（`Registry` 未公开权限档）：没有给出。
- 队伍聊天：历史条数上限、是否持久化、发言长度：没有给出。
- 个人统计：距离按整格累计，击败按生物种类字符串分项；界面展示的单位未定。
- 圈地界面与队伍面板：界面绘制、点选交互、队伍路标列表的来源由客户端接线；规则只给区块显示与额度。
- 接线时需要：方块登记（门锁、邮箱、家标记、界碑）、物品登记（钥匙、信件）、中文名、`mw-play` 存档（`DoorLock`、`Mailbox`、`PlayerStats` 已可序列化，其余为运行期状态）。
