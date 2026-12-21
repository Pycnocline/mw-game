# tools-powered-suit-later 分片

动力服后期内容 14 项：二、三、四级背包电池，二、三、四级电钻，推进背带，护盾胸甲，急救注射器与急救药剂，充电座，以及电钻精准模式、推进背带悬停、动力服状态面板三个数据条目。规则见 `mw_gear::tools_powered_suit_later`（`mod.rs` 放电量记账、槽位、电池充电，`actions.rs` 放挖掘、推进、护盾、急救与状态面板）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；数据条目不定档 |
| `fields.class` | 登记册类别：`gear`；充电座为 `device`（说明写“普通设备”） |
| `fields.slot` | 部件槽位：`battery`、`drill`、`thruster`、`shield_chest`；三种电池共用 `battery` 槽（`shares_slot_with`） |
| `fields.capacity` | 电量容量；说明没给的填 `null` |
| `fields.charge_others_per_s_max` | 二级电池每秒最多给其他部件充的电量 |
| `fields.charges_suit_parts` / `fields.charges_handheld_tools` | 三、四级电池可给动力服其他部件与手持电动工具充电 |
| `fields.cost_per_dig` / `fields.efficiency` / `fields.chain_range` | 电钻每次挖掘耗电、效率、连挖范围；三、四级只写“逐级提高”，数值填 `null` |
| `fields.precise_mode` | 四级电钻可用精准模式 |
| `fields.blocks_taken` / `fields.drops_block_as_is` / `fields.affects_chain_mining` / `fields.replaces_area_clear` / `fields.requires_drill_tier` | 精准模式：只采一格、方块原样掉落、不影响连挖、不替代区域建造器的清除、四级起可用 |
| `fields.hover_per_s` / `fields.ascend_per_s` / `fields.glide_per_s` | 推进背带每秒耗电：悬停 100、上升 100、滑翔 20 |
| `fields.toggle` / `fields.altitude_limit` / `fields.cost_percent_of_ascend` / `fields.depleted_slow_fall_unchanged` | 悬停开关：定高，高度限制数值未给（`null`），耗电为上升的 50%，电量耗尽缓降规则不变 |
| `fields.cost_per_damage` / `fields.needs_shield_relay` | 护盾胸甲每挡 1 点伤害耗 200 电，需要连接护盾中继 |
| `fields.attaches_to` / `fields.uses_vials` / `fields.cooldown_s` / `fields.heal_amount` / `fields.power_cost` / `fields.vial_source` | 急救注射器：胸甲附件，每次 1 支药剂，冷却 300 秒，回血“大半”未给具体量、耗电未给（`null`），药剂由生产线制造 |
| `fields.carry_max` / `fields.source` / `fields.from_mob_drop` | 急救药剂：背包最多 3 支，工厂产出，不来自生物掉落 |
| `fields.lists` / `fields.warn_when_shield_without_relay` | 状态面板列出各部件开关、剩余电量、护盾连接状态，无中继时明确提示 |
| `fields.checks_input_face_power_tier` / `fields.charges` / `fields.required_power_tier` | 充电座按输入面检查供电等级，给部件与电池充电；所需等级未给（`null`） |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。无配方：Issue 没给配方、耗时与机器。

## 待设计

- 三、四级背包电池与电钻：只写“逐级提高”，容量、挖掘速度、连挖范围、每秒充电上限均未给。
- 推进背带：登记册两处说法不一致。背带条目写“悬停与上升每秒 100”，悬停开关条目写“开启后定高，耗电为上升的一半”。规则里把两者分开：`ThrusterMode::Hover` 每秒 100，`ThrusterMode::HoverLock`（悬停开关开启后的定高）每秒 50。需要确认是否应合并。
- 悬停开关的“高度限制”数值：未给。
- 急救注射器：耗电量、“大半血量”的具体回复量未给；`Medkit::use_once` 的耗电以参数传入，回血由调用方处理。
- 急救药剂：生产线配方未给；背包放不下时多出的药剂去向（`add_vials` 只返回放不下的数量）。
- 充电座：各输入面需要的供电等级、充电速度未给；规则里没有充电座逻辑，电池给部件充电用 `distribute`，速率由调用方传入。
- 电池给其他部件充电的优先顺序：未给，规则里按传入顺序先充先满；充电按整秒结算，不足一秒的量由调用方累计。
- 护盾电量不足时的行为：规则里挡得住几点算几点，余下落到身上。
- 电钻精准模式“不影响连挖”的确切含义：规则里只在精准模式下把采集格数定为 1，连挖由调用方另算。

## 接线时需要的东西

- 物品与方块（充电座）登记、贴图模型、状态面板界面、悬停开关与精准模式切换键位。
- 挖掘处调用 `dig` 与 `DrillMode::blocks_taken`；坠落、受击处调用 `thrust`、`shield_absorb`；动力服每秒调用 `distribute` 给其他部件充电。
- 护盾中继的存在判定、手持电动工具的充电接口。
