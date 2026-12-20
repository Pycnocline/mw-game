# tools-accessory-slots 分片

拾取磁环、疾行腰带、夜视头饰、矿工戒指、缓降护符与 5 种槽类，共 6 条 16 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别，全部为 `gear` |
| `fields.slot` | 饰品可放入的槽类：`head`、`necklace`、`ring`、`belt`、`charm` |
| `fields.effect_class` | 效果类：`pull`（吸取）、`speed`（移速）、`night_vision`（夜视）、`dig`（挖掘）、`fall`（跌落）；同效果类只取数值最高的一件 |
| `fields.pull_radius` | 吸取半径，格，磁环 1/2/3 型为 5/8/12 |
| `fields.speed_pct` | 移速加成百分比，腰带 1/2/3 型为 10/15/20 |
| `fields.min_brightness` | 夜视头饰的画面亮度下限 8 |
| `fields.efficiency_pct` | 挖掘效率加成百分比，矿工戒指 1/2/3 型为 10/20/30 |
| `fields.fall_damage_pct` | 缓降护符的坠落伤害减免百分比 50（减半） |
| `fields.capacity` | 槽类的槽位数（暂定） |

规则见 `mw_gear::tools_accessory_slots`：饰品放进自己声明的槽类，槽位满则拒绝；同效果类只取最高值，其余记为“已被覆盖”；未登记的槽类（如耳环）由 `SlotKind::parse` 拒绝。5 个槽类条目标 `provisional: true`，因为 Issue 只给了槽类标识，槽位数取自尚未确认的设计提案（头饰 1、项链 1、戒指 2、腰带 1、护符 1）。

## 待设计

- 槽位数量：Issue 未给，上面的数值是提案，待维护者确认。
- 配方：Issue 没有给出任何饰品的用料，不编造，所以没有 `fields.recipes`。
- 吸取的飞行速度、吸取是否穿墙：未给，规则只判定“是否在半径内”（球形、含边界）。
- 夜视的“画面亮度”与夜晚亮度选项、头盔镜片的关系：属于其他分组，这里只做“至少 8”。
- 坠落伤害减半的取整：当前奇数向上取整（3 点变 2 点），避免 1 点伤害被完全抹掉。
- 移速、挖掘加成向下取整。
- 死亡时饰品是否保留：设计提案写保留，Issue 说明列未给，规则层不处理。
- 同效果类同值时哪件生效：当前先戴的生效。
