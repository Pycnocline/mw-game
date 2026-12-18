# 工具与辅助 · 内容清单 · 手持工具、部件与武器

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出组装工具、材料特性、改装槽、熟练度、武器与手持小工具所需的全部条目。对应篇目：`modular-tools`、`tool-mastery`、`tool-material-traits`、`tool-extra-slots`，以及 `misc-gadgets`、`dual-wield-combat`、`offhand-slot` 中涉及手持工具的部分。

**ID 约定**　全部为 `base:` 加小写下划线。表中 `{轴}` 表示按轴展开成多条，轴的取值见总览 `content.md` 的“展开轴”表。已有标识原样沿用并在名称后标“（已有）”。档位 `t0` 至 `t9` 为能级（含义见总览），“—”表示不分档。

**档位含义**　部件与工具的档位取材料的工艺档位，硬度等级取档位与 4 的较小值。

## 工具材料声明（数据条目）（9 条）

每种可做工具的材料一条声明，数值写在材料表的 `tool` 字段里。每个硬度等级最多 4 种材料。性能特性为建议值，评审时可调。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:toolmat_wood` | 木 | t0 | 硬度 0，效率 2，基础耐久 60，握柄系数 100；无特性 | `modular-tools` |
| `base:toolmat_flint` | 燧石 | t1 | 硬度 1，效率 4，基础耐久 120；不可做握柄；特性锋利 | `modular-tools` |
| `base:toolmat_bone` | 骨 | t1 | 硬度 1，手工成形；特性轻巧 | `modular-tools` |
| `base:toolmat_bronze` | 青铜 | t2 | 硬度 2，效率 6，基础耐久 400，握柄系数 120，箍件 +50；特性导热 | `modular-tools`、`tool-material-traits` |
| `base:toolmat_iron` | 铁 | t2 | 硬度 2，与青铜同档的替代材料，无特性，价格更低 | `tool-material-traits` |
| `base:toolmat_steel` | 钢 | t3 | 硬度 3，效率 7，基础耐久 800，握柄系数 150，箍件 +100；特性坚韧 | `modular-tools` |
| `base:toolmat_nickel_steel` | 镍钢 | t3 | 硬度 3，高耐久低效率的合金；特性锋利 | `tool-material-traits` |
| `base:toolmat_titanium` | 钛 | t4 | 硬度 4，轻而硬；特性自愈 | `tool-material-traits` |
| `base:toolmat_tungsten` | 钨 | t5 | 硬度 4（取档位与 4 的较小值），耐久最高；特性坚韧 | `tool-material-traits` |

## 部件与模具（98 条）

部件是普通物品，可进订单、可存仓库。刃部 2 份、握柄 1 份、箍件 1 份材料。燧石不可做握柄。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:blade_{shape}_{mat}` | {材料}{形状}刃部 | t0–t5 | 决定硬度等级、效率、基础耐久和特性；7 种形状 × 9 种材料 | `modular-tools` |
| `base:handle_{hmat}` | {材料}握柄 | t0–t5 | 耐久系数；8 种材料（燧石不可用） | `modular-tools` |
| `base:binding_{mat}` | {材料}箍件 | t0–t5 | 固定耐久加值；9 种材料 | `modular-tools` |
| `base:pattern_{part}` | {部件}纸样 | t0 | 手工成形用的纸样，每种形状一个，含握柄与箍件 | `modular-tools` |
| `base:mold_{part}` | {部件}铸模 | t1 | 首次用某形状时用木部件压出的黏土铸模，之后反复使用，金属部件浇铸必需 | `modular-tools` |

## 整件工具与武器（10 条）

整件工具是一种物品标识，部件组合写在物品数据里；耐久归零为“损坏”状态而不是消失。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tool_pickaxe` | 镐 | t0–t5 | 挖石与矿，硬度等级决定可挖范围 | `modular-tools`、`tool-mastery` |
| `base:tool_axe` | 斧 | t0–t5 | 砍树、拆木质方块 | `modular-tools` |
| `base:tool_shovel` | 锹 | t0–t5 | 挖土、沙、砾 | `modular-tools` |
| `base:tool_hammer` | 锤 | t0–t5 | 敲碎岩石；兼作框架方块的朝向切换工具 | `modular-tools`、`frame-blocks` |
| `base:tool_knife` | 刀 | t0–t5 | 割取与近战，伤害低、速度快 | `modular-tools` |
| `base:tool_sword` | 剑 | t0–t5 | 近战主武器，锋利特性加伤害（补充：原稿只写“攻击伤害”，需一种正式武器形状） | `tool-material-traits` |
| `base:tool_spear` | 矛 | t0–t5 | 近战长距，打击范围多半格（补充） | `tool-material-traits` |
| `base:blowtorch` | 喷灯 | t2 | 手持燃料工具，燃料可直接取自远行背囊的燃油罐 | `expedition-pack` |
| `base:repair_kit` | 野外修补包 | t1 | 一次性消耗品，手持使用恢复当前工具 25% 耐久，每把工具每游戏日限 3 次；不能替代修复台拆装（补充） | `modular-tools` |
| `base:training_dummy` | 训练木桩 | t0 | 放置后挨打显示每次伤害与每秒伤害，不掉血不反击；用来比较材料、特性与改装的实际效果（补充） | `tool-material-traits`、`tool-extra-slots` |

## 首版不做（4 条）

玩家远程武器设计稿未采纳（只采纳格挡），登记标识留作扩展，不进首版数量。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:bow` | 弓（首版不做） | t1 | 远程武器，耐久与握柄相同规则 | `dual-wield-combat` |
| `base:arrow_{flint,bronze,steel}` | {材料}箭（首版不做） | t1–t3 | 弓的弹药，随材料提高伤害 | `dual-wield-combat` |

## 制作与维护设备（7 条）

部件、修复与改装各需一台设备。供电档按 0004 检查输入面。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:workbench` | 工作台（已有） | t0 | 3×3 手工制作，损坏工具的修复也在此完成 | `modular-tools` |
| `base:carving_bench` | 刻模台 | t0 | 用纸样把木、燧石、骨直接成形为部件，不需要熔炼 | `modular-tools` |
| `base:melt_pool` | 熔炼池 | t1 | 只熔化，不加产量；每种液体单独计量，按微份记账 | `modular-tools` |
| `base:casting_table` | 浇铸台 | t1 | 把熔池里的液体浇入部件模，整份扣除，不足一个部件不开浇 | `modular-tools` |
| `base:repair_bench` | 修复台 | t1 | 拆下改装件并返还一半材料，也可批量修复 | `modular-tools`、`tool-extra-slots` |
| `base:mod_bench` | 改装台 | t3 | 消耗 1 个精密改装套件，60 秒为工具加 1 个改装槽，每把工具限一次，需供电 | `tool-extra-slots` |
| `base:precision_kit` | 精密改装套件 | t3 | 改装台的消耗品，三级产线可订单生产 | `tool-extra-slots` |

## 改装件（7 条）

每把工具 3 个改装槽，熟练度最多再加 2 槽，改装台加 1 槽，满配 6 槽。加速合计上限 +30% 效率，加固合计上限 +50% 耐久。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:mod_haste_{1,2,3}` | 加速改装件 {1,2,3} 型 | t1–t3 | 效率 +10% / +20% / +30%，同类取上限 | `modular-tools` |
| `base:mod_reinforce_{1,2,3}` | 加固改装件 {1,2,3} 型 | t1–t3 | 耐久 +20% / +35% / +50%，同类取上限 | `modular-tools` |
| `base:mod_timber` | 伐木改装件 | t2 | 仅斧；砍倒一棵树时整棵相连原木一次完成（上限 64 块，每块仍耗耐久；只算同一棵树，不连锁到别的树）（补充） | `modular-tools` |

## 特性与等级（数据条目）（9 条）

特性只取刃部。熟练度等级与奖励是固定表，不单列条目。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:trait_{tough,light,conductive,regen,keen}` | 特性 坚韧/轻巧/导热/自愈/锋利 | — | 坚韧：每 4 次耗耐久只扣 3 次；轻巧：效率 +1；导热：矿石直接掉落熔炼产物；自愈：每 60 秒回 1 点；锋利：攻击 +2 | `tool-material-traits` |
| `base:mastery_level_{2,3,4,5}` | 熟练度 2 至 5 级奖励 | — | 2 级槽 +1，3 级效率 +10%，4 级槽 +1，5 级淬炼（硬度等级 +1，仅一次） | `tool-mastery` |

## 隐含项与交界

1. 补充项（剑、矛、野外修补包、训练木桩、伐木改装件）标注“补充”，设计稿只提到伤害或附带效果而没有具体物品，需维护者确认。弓与箭设计稿未采纳，已改为首版不做；拾取与照明改装件与拾取磁环、矿灯头饰重复，已删除。
2. 部件材料本身（锭、粉、液体）属于 `materials.md`，本表只列由它们做出的部件。
3. 扳手、雕刻刀、喷涂罐等不属于“工具材料”体系的小工具见 `content-utility.md` 与 `content-building.md`。
4. 盾牌与护甲部件见 `content-wear.md`。
