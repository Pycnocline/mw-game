# 工具与辅助 · 内容清单 · 护甲、随身与饰品

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出组装护甲、盾牌、动力服、背包、远行背囊、睡袋、饰品栏与饰品。对应篇目：`modular-armor`、`powered-suit`、`accessory-slots`、`accessory-trinkets`、`offhand-slot`、`dual-wield-combat`、`expedition-pack`、`backpacks`、`field-bedroll`。

**ID 约定**　同 `content-equipment.md`：`base:` 加小写下划线，`{轴}` 为展开，展开轴见总览。成套物品用档位后缀 `_t0` 至 `_t9`。

**档位含义**　护甲与盾牌的档位对应材料工艺档；动力服部件的档位即所需供电等级（二级、三级、四级）。

## 护甲部件与整件（31 条）

护甲不加重量与速度惩罚。防护点：皮 1、青铜 2、钢 3、钛 4（补充）。伤害公式 伤害 × 100 ÷ (100 + 4 × 防护点)。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:plate_{slot4}_{amat}` | {材料}{部位}甲片 | t0–t4 | 4 部位 × 4 材料；甲片用量头 2、胸 4、腿 3、脚 2 份 | `modular-armor` |
| `base:lining_{leather,cloth,wire_mesh}` | {皮/布/钢丝网}衬里 | t0–t3 | 决定耐久：皮 100、布 150、钢丝网 300 | `modular-armor` |
| `base:fastener_{plain,bronze,steel,titanium}` | {素/青铜/钢/钛}扣件 | t0–t4 | 每件一个特性，由扣件材料决定 | `modular-armor` |
| `base:armor_{slot4}` | {部位}护甲整件 | t0–t4 | 组装产物，损坏后保留，修复后可用；每件 2 个改装槽 | `modular-armor` |
| `base:armor_mod_fireproof` | 防火改装件 | t2 | 免疫熔岩接触伤害，5 秒冷却 | `modular-armor` |
| `base:armor_mod_featherfall` | 缓降改装件 | t2 | 坠落伤害减半 | `modular-armor` |
| `base:armor_mod_night_lens` | 夜视镜片 | t3 | 仅头盔，画面亮度至少 8，不改变生物生成 | `modular-armor`、`night-darkness` |
| `base:armor_mod_breath` | 水下呼吸改装件 | t3 | 仅头盔，延长水下停留；饰品栏不再另做潜水项链（补充） | `modular-armor` |

## 盾牌（副手）（4 条）

格挡值满值 100，每挡 1 点伤害耗 5。木盾为首件，其余只提高满值。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:shield_{wood,bronze,steel,titanium}` | {木/青铜/钢/钛}盾 | t0/t2/t3/t4 | 按住右键举盾，正前方左右 45 度内格挡；满值 100 / 150 / 200 / 250（后三者为建议值） | `dual-wield-combat`、`offhand-slot` |

## 充能动力服（5 条）

统一能量单位，不提供传送。推进背带限高地表以上 64 格，电量耗尽缓降。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:suit_battery_t2` | 背包电池 | t2 | 容量 100,000，每秒最多给身上其他部件充 200 | `powered-suit` |
| `base:suit_drill_t2` | 电钻 | t2 | 容量 40,000，每次挖掘耗 50，效率 12 | `powered-suit` |
| `base:suit_thruster_t3` | 推进背带 | t3 | 容量 200,000，悬停与上升每秒 100，滑翔每秒 20 | `powered-suit` |
| `base:suit_shield_chest_t4` | 护盾胸甲 | t4 | 容量 500,000，每挡 1 点伤害耗 200 | `powered-suit` |
| `base:charge_dock` | 充电座 | t2 | 普通设备，按输入面检查供电等级，给动力服部件与电池充电 | `powered-suit` |

## 背包与背囊（14 条）

背包不可嵌套。升级配方保留内容。捡拾过滤最多 9 种。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:pack_cloth` | 布袋 | t0 | 9 格；布与绳制作 | `backpacks` |
| `base:pack_leather` | 皮背包 | t1 | 18 格；皮革与铜扣 | `backpacks` |
| `base:pack_reinforced` | 加固背包 | t2 | 36 格；钢扣与合成布 | `backpacks` |
| `base:pack_expedition` | 远行背囊 | t2 | 24 格物品加 2 个液体罐（每罐 8,000 毫升），内置 3×3 手工台，可放置成上锁箱子 | `expedition-pack` |
| `base:field_bedroll` | 睡袋 | t1 | 手持展开，不改变重生点，醒来自动收回；联机按多数人睡觉计数 | `field-bedroll` |
| `base:cloth` | 布 | t0 | 背包、睡袋、衬里的基础材料，来自羊毛或植物纤维纺线 | `backpacks` |
| `base:rope` | 绳 | t0 | 背包与绳桥用，由植物纤维拧成 | `backpacks` |
| `base:leather` | 皮革 | t1 | 由生皮鞣制，护甲衬里与皮背包的材料 | `backpacks`、`modular-armor` |
| `base:synthetic_cloth` | 合成布 | t2 | 加固背包材料，工厂产出，不依赖生物掉落 | `backpacks` |
| `base:wire_mesh` | 钢丝网 | t3 | 护甲衬里的高耐久材料，工厂拉丝编网 | `modular-armor` |
| `base:clasp_{copper,steel}` | {铜/钢}扣 | t1–t2 | 背包扣件 | `backpacks` |
| `base:canister_copper` | 铜罐 | t2 | 远行背囊的液体罐部件，只装水、燃油、冷却液 | `expedition-pack` |
| `base:pack_hose` | 背囊软管 | t2 | 手持，三种模式：从方块或地面吸取液体入罐、向外倾倒、饮用清水；一次 1,000 毫升；只对远行背囊起效（补充） | `expedition-pack` |

## 饰品栏与饰品（22 条）

固定 5 种槽类（头饰 1、项链 1、戒指 2、腰带 1、护符 1，共 6 格），不允许扩展新槽类。同一效果类只取数值最高的一件，死亡不掉落。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:trinket_magnet_ring_{1,2,3}` | 拾取磁环 {1,2,3} 型 | t1–t3 | 效果类“吸取”：半径 5 / 8 / 12 格内掉落物飞向玩家 | `accessory-slots` |
| `base:trinket_swift_belt_{1,2,3}` | 疾行腰带 {1,2,3} 型 | t1–t3 | 效果类“移速”：+10% / +15% / +20% | `accessory-slots` |
| `base:trinket_night_visor` | 夜视头饰 | t3 | 效果类“夜视”：画面亮度至少 8 | `accessory-slots`、`night-darkness` |
| `base:trinket_miner_ring_{1,2,3}` | 矿工戒指 {1,2,3} 型 | t1–t3 | 效果类“挖掘”：效率 +10% / +20% / +30% | `accessory-slots` |
| `base:trinket_crafter_ring_{1,2,3}` | 工匠戒指 {1,2,3} 型 | t1–t3 | 效果类“返料”：手工制作返还主材料 5% / 10% / 15%，余量保存在戒指上 | `accessory-trinkets` |
| `base:trinket_compass_necklace` | 寻路项链 | t2 | 效果类“指引”：屏幕边缘显示最近路标方向（补充） | `map-waypoints` |
| `base:trinket_featherfall_charm` | 缓降护符 | t2 | 效果类“跌落”：坠落伤害减半（补充，补护符槽） | `accessory-slots` |
| `base:trinket_headlamp` | 矿灯头饰 | t2 | 效果类“照明”：身周亮度 8 的光照，不放方块，随人移动；与夜视头饰同占头饰槽，二选一（补充，代替已删的照明改装件） | `night-darkness`、`accessory-slots` |
| `base:trinket_calm_charm` | 安抚护符 | t2 | 效果类“安抚”：守护生物的转敌对半径由 16 格减为 8 格，已转敌对的不受影响（补充） | `neutral-anger`、`accessory-slots` |
| `base:slot_{head,necklace,ring,belt,charm}` | 槽类 头饰/项链/戒指/腰带/护符 | — | 数据条目：槽类标识，扩展内容只能声明使用这 5 种 | `accessory-slots` |

## 隐含项与交界

1. 饰品栏当前填充：头饰 夜视头饰/矿灯头饰，项链 寻路项链，戒指 拾取磁环/矿工戒指/工匠戒指，腰带 疾行腰带，护符 缓降护符/安抚护符。项链与护符槽较空，是有意控制，扩展内容只能占已有槽类。
2. 已删除的补充项：潜水项链（与水下呼吸改装件重复）、耐火护符（与防火改装件重复）。
3. 未登记的原料（锭、粉、液体、生皮、羊毛）归材料篇与 `content-mobs.md`。皮革由生皮鞣制，必须另有非战斗来源，已在 `content-mobs.md` 的掉落表标出。
4. 动力服的电池与充电依赖发电与储能类，本表只列装备本体。
5. 滑翔翼在 `content-utility.md`，它与推进背带共享“滑翔”规则。
