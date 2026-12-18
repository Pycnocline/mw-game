# 工具与辅助 · 详细内容清单（总览）

**状态**　提案，待维护者确认。关联 Issue #165。

本目录 48 篇设计稿只写了机制，没有逐项列出需要做出来的内容。这份清单把每篇涉及的工具、武器、防具、背包、饰品、改装件、建造工具、方块变体、装饰与家具、门桥栈道、灯具、功能方块、小物件、地图导航物品、奖励、奖杯、生物与材料部件逐条登记，并补上设计稿隐含但漏写的必需内容（每档变体、各材料的工具头与握柄、信号开关、灯泡镜片等）。条目全部使用本项目自己的名称，不要求与任何参考内容一一对应。

清单分为 12 个子文件（6 个条目表、3 个第三轮补充表、2 个玩法循环表加 1 个覆盖核对），本文件只放约定、索引、汇总、有意不做与待补事项。第二轮按“尽可能详细，不要漏东西和玩法”的要求查漏，补充了条目并新增 `content-loops.md`。第三轮（Issue #205）把每篇设计稿的参考来源逐个对照真实内容列表，补出 251 条条目与 52 个循环，新增 `content-extra-gear.md`、`content-extra-build.md`、`content-extra-guide.md`、`content-loops-2.md` 与 `content-coverage.md`，并把“有意不做”扩到 36 条。

## ID 与档位约定

1. 标识为 `base:` 加小写下划线，全局唯一。`assets/packs/default/blocks.json` 已登记的标识原样沿用，并在名称后标“（已有）”。
2. 档位后缀沿用 `_t0` 至 `_t9`，同一系列物品的档位写在后缀里；单件物品的档位只写在“档位”列。
3. `t0` 为手工与原始（无需供电），`t1` 至 `t9` 对应 0004 的能级。本类条目大多落在 `t0` 至 `t6`，更高档由材料与设备类扩展。阶段标注 G0 至 G4、I1 至 I5 见基础沙盒提案与 0004。
4. 表中 `{轴}` 表示展开：名称与标识按轴取值逐条生成。`{a,b,c}` 是字面取值列表。数量汇总按展开后的条目计。
5. “数据条目”不是物品：包括材料声明、特性、外观属性值、贴花、章节、掉落表、权限档、界面功能标识。它们要登记标识，但不进存储与物流。
6. 标“补充”的条目是设计稿隐含但没写明的必需内容，需维护者确认。标“扩展”的条目设计稿明确首版不做，单列在汇总中。

## 展开轴

| 轴 | 取值 | 个数 |
| --- | --- | ---: |
| `mat`（工具材料） | `wood`、`flint`、`bone`、`bronze`、`iron`、`steel`、`nickel_steel`、`titanium`、`tungsten` | 9 |
| `hmat`（握柄材料（无燧石）） | `wood`、`bone`、`bronze`、`iron`、`steel`、`nickel_steel`、`titanium`、`tungsten` | 8 |
| `shape`（刃部形状） | `pickaxe`、`axe`、`shovel`、`hammer`、`knife`、`sword`、`spear` | 7 |
| `part`（部件种类（形状加握柄与箍件）） | `pickaxe`、`axe`、`shovel`、`hammer`、`knife`、`sword`、`spear`、`handle`、`binding` | 9 |
| `slot4`（护甲部位） | `head`、`chest`、`legs`、`feet` | 4 |
| `amat`（护甲材料） | `leather`、`bronze`、`steel`、`titanium` | 4 |
| `color8`（涂料与织物颜色） | `white`、`black`、`red`、`orange`、`yellow`、`green`、`blue`、`purple` | 8 |

## 子文件索引

| 文件 | 范围 | 物品类 | 扩展项 | 数据条目 | 合计 |
| --- | --- | ---: | ---: | ---: | ---: |
| `content-equipment.md` | 手持工具、部件、武器与改装 | 122 | 4 | 18 | 144 |
| `content-wear.md` | 护甲、盾牌、动力服、背包、饰品 | 71 | 0 | 5 | 76 |
| `content-building.md` | 建造工具、方块变体、装饰家具、门桥走道、灯具、标线 | 94 | 14 | 73 | 181 |
| `content-utility.md` | 便利方块、小物件、地图导航、查询界面 | 15 | 1 | 29 | 45 |
| `content-guide.md` | 任务、指南、奖励袋、兑换、奖杯、宝库 | 35 | 0 | 49 | 84 |
| `content-mobs.md` | 生物、变种、精英、守护、炮台、掉落 | 43 | 0 | 16 | 59 |
| `content-loops.md` | 玩法循环：47 条循环加 3 行首版不做说明 | — | — | — | — |
| `content-extra-gear.md` | 第三轮：工具回收、动力服升级、背包、生物与防御补充 | 49 | 0 | 33 | 82 |
| `content-extra-build.md` | 第三轮：建造器升级、外观、信号与门、灯具与标记补充 | 40 | 0 | 51 | 91 |
| `content-extra-guide.md` | 第三轮：任务、宝库、查询、导航与社交补充 | 21 | 0 | 57 | 78 |
| `content-loops-2.md` | 第三轮玩法循环：52 条 | — | — | — | — |
| `content-coverage.md` | 覆盖核对：按设计篇列出核对结论与未取到说明 | — | — | — | — |
| 合计 | | 490 | 19 | 331 | 840 |

## 48 篇与子文件的对应

| 篇目 | 出现的子文件 |
| --- | --- |
| `accessory-slots` | `content-wear.md` |
| `accessory-trinkets` | `content-wear.md` |
| `animated-doors` | `content-building.md` |
| `area-builder` | `content-building.md` |
| `backpacks` | `content-utility.md`、`content-wear.md` |
| `base-turrets` | `content-building.md`、`content-mobs.md` |
| `block-variants` | `content-building.md` |
| `blueprint-projection` | `content-building.md` |
| `builder-wand` | `content-building.md` |
| `catwalks` | `content-building.md` |
| `claims-and-homes` | `content-utility.md` |
| `coin-exchange` | `content-guide.md` |
| `display-furniture` | `content-building.md` |
| `drawbridge` | `content-building.md` |
| `dual-wield-combat` | `content-equipment.md`、`content-wear.md` |
| `elite-mobs` | `content-mobs.md` |
| `expedition-pack` | `content-equipment.md`、`content-wear.md` |
| `field-bedroll` | `content-wear.md` |
| `find-item` | `content-utility.md` |
| `floodlights` | `content-building.md`、`content-utility.md` |
| `floor-markings` | `content-building.md` |
| `frame-blocks` | `content-building.md`、`content-equipment.md` |
| `guide-pages` | `content-guide.md` |
| `hostile-fauna` | `content-mobs.md` |
| `inventory-sorting` | `content-utility.md` |
| `look-at-info` | `content-utility.md` |
| `map-waypoints` | `content-utility.md`、`content-wear.md` |
| `micro-tiles` | `content-building.md` |
| `misc-gadgets` | `content-utility.md` |
| `mob-variants` | `content-mobs.md` |
| `modular-armor` | `content-wear.md` |
| `modular-tools` | `content-equipment.md` |
| `neutral-anger` | `content-mobs.md` |
| `night-darkness` | `content-building.md`、`content-equipment.md`、`content-mobs.md`、`content-utility.md`、`content-wear.md` |
| `offhand-slot` | `content-wear.md` |
| `powered-suit` | `content-wear.md` |
| `process-diagrams` | `content-utility.md` |
| `puzzle-vaults` | `content-guide.md` |
| `quest-guidance` | `content-guide.md` |
| `recipe-lookup` | `content-utility.md` |
| `reward-bags` | `content-guide.md` |
| `shape-cutting` | `content-building.md` |
| `tool-extra-slots` | `content-equipment.md` |
| `tool-mastery` | `content-equipment.md` |
| `tool-material-traits` | `content-equipment.md` |
| `trophies` | `content-guide.md` |
| `utility-blocks` | `content-utility.md` |

## 数量汇总

- 物品、方块与设备条目：490（含展开；第二轮后 380，第三轮新增 110）。
- 扩展项（首版不做）：19（弓与箭 4、锯台与形状与微刀与微型方块 6、旗帜 8、队伍旗 1）。
- 数据条目：331（第二轮后 190，第三轮新增 141）。
- 总计：840。第二轮新增 90 条、删除 11 条（510 + 90 − 11 = 589）；第三轮新增 251 条（物品类 110、数据条目 141），589 + 251 = 840。
- 生成物条目：每种生物一个，按 `base:spawn_` 规则派生，不计入上面的总数。
- 其中沿用已有标识 4 个（`base:workbench`、`base:torch`、`base:chest`、`base:warehouse`），其余均为新增。

## 待补与其他类交界

1. **材料与资源**：锭、粉、液体、矿石与矿床探测归材料与矿床类。这里只登记由它们做出的部件和工具材料声明。皮革、布、绳、合成布、钢丝网、扣件、铜罐为工具类需要的普通材料，若材料类已有同名标识需合并，以先合入的为准。
2. **线缆、总线与物流**：联网存储终端、线缆、管道在物流与工业类。本类的查找、区域建造器取料与兑换机只读它们。
3. **电力与信号**：拉杆、按钮、压力板只是最简单的信号源，复杂逻辑与线缆信号留给电力类。动力服的电池与充电依赖发电与储能。
4. **世界生成**：谜题宝库、守护区域与精英刷新规则归世界类，这里只登记标识。
5. **未覆盖的玩家需求**：交通工具与远行运输（`expedition-pack` 与 `utility-blocks` 提到交给运输类）、更多家具与装饰色板，都可在后续扩展；钥匙与门锁已在本轮补入 `content-building.md`。
6. **补充项汇总**：第一轮的补充项经第二轮处置，见下面“上一版补充项处置”。仍保留的补充项（剑、矛、水下呼吸改装件、信号开关、混凝土、砖、椅桌地毯、走道楼梯、提灯、路灯、灯带、领地界碑、滑翔蝠）与本轮新增项都标“补充”，需维护者逐项确认。
7. **区域建造器档位不一致（提议）**：区域建造器篇一边说“三级产线后出现”，一边给出一级至三级的区域上限与速率。第一轮把它写成 t1 至 t3，与“三级后出现”矛盾。第二轮提议：设备标识改为 `base:area_builder_{l1,l2,l3}`，“型”表示能力等级，与产线级别脱钩；一型 16 立方、每秒 20 块，在三级产线（t3）解锁，二型 32 立方、每秒 80 块随四级产线（t4）出现，三型 64 立方、每秒 320 块随五级产线（t5）出现。每块 10 能量，三型满速耗电 3,200 每秒，与 t5 供电量级吻合。待维护者确认，也可改为“一型至三型同时在 t3 解锁，只由配方成本区分”。
8. **设计稿首版不做，这里只登记**：锯台与形状、微刀与微型方块、弓与箭、旗帜与队伍旗，均在对应子文件标“首版不做”，不进首版数量。

## 上一版补充项处置

| 补充项 | 处置 | 理由 |
| --- | --- | --- |
| 弓、箭（3 种材料） | 首版不做 | 设计稿只采纳格挡，没有玩家远程武器 |
| 拾取改装件 | 删除 | 与拾取磁环效果重复 |
| 照明改装件 | 删除 | 由矿灯头饰与提灯代替，避免改装槽堆光照 |
| 潜水项链 | 删除 | 与水下呼吸改装件重复 |
| 耐火护符 | 删除 | 与防火改装件重复 |
| 壁灯 | 删除 | 吸顶灯可贴任意面 |
| 凳子、书架、柜子、花盆 | 删除 | 分别与椅子、展示架、箱子、地毯外观重复，家具外观按材质规则 |
| 旗帜 8 色、队伍旗 | 首版不做 | 队伍用队伍面板，装饰用地毯与展示框 |
| 犬项圈、犬粮 | 删除 | 驯服改为喂油脂，少两个必需物品 |
| 剑、矛、混凝土、砖、椅、桌、地毯、走道楼梯、提灯、路灯、灯带、领地界碑、滑翔蝠、信号开关 | 保留 | 玩法或建造系统确实需要 |
| 区域建造器档位 | 改名并给提议 | 见上面“待补与其他类交界”第 7 项 |

## 有意不做

下面是参考内容里常见、但本项目有意不做的方向，用我们自己的话列出。每条给出理由，改变主意时需要新的设计稿。共 36 条，第 21 至 36 条为第三轮新增。

1. **连锁挖整条矿脉的工具效果**：与区域建造器、动力电钻的分工重叠，且削弱手工采矿的节奏。只做同一棵树的整树砍伐。
2. **特种箭矢（爆炸、毒、冰等）与箭袋**：玩家远程武器首版不做，特种弹药会拉高数值与背包负担。
3. **双持近战**：占用左右键，与放置和使用冲突；只做副手格挡。
4. **喷气背包式持续飞行与传送**：削弱远行与物流，推进背带有高度与电量限制。
5. **骑乘生物、充气船、直升背包等载具**：交通与远行运输另有设计，本类只做滑翔翼。
6. **魔法类饰品与附魔**：魔法类单独设计，饰品只用 5 种槽类和数值效果。
7. **经验瓶与吸经验设备**：本项目没有经验系统。
8. **自动破坏器、自动放置器、物品炮**：属于工业设备，不放进便利方块。
9. **战斗数值叠加类改装（暴击、吸血、反伤）**：护甲改装只服务探索与工厂作业，战斗加成保持克制。
10. **玩家之间的传送请求与通用传送命令**：削弱远行，只做回家点。
11. **区块常驻加载**：与“只有在线时才推进”冲突，是性能风险。
12. **无材料的创造式整块复制**：区域建造器必须从背包或联网存储取料，缺料就停。
13. **自由文字与手绘贴花、画布**：自由文字首版不做，贴花只用固定图案与数字。
14. **彩色灯光混色与大量灯色**：光照只做亮度，不做颜色，指示灯只有三态。
15. **按每种木材与石材重复做家具**：家具外观按材质规则，不单列材质变体。
16. **数百个成就的列表**：只做里程碑与挑战两类，奖杯不提供属性。
17. **小地图上显示敌对生物与他人**：地图只记看见过的地表与洞穴，不开透视。
18. **耕作与食物工具**：归农业与食物类，本类不放。
19. **外观换装层与披风**：只在护甲架上展示实装，不另做一层外观，避免两套数据。
20. **固定首领战与刷怪陷阱**：难度来自精英与宝库，生物生成由世界类规则控制，玩家不能造刷怪装置。
21. **永久提高生命上限的道具**：与“不加额外生存惩罚、战斗数值克制”冲突，血量只由护甲与动力服急救附件调节。
22. **地雷与会爆炸的地面陷阱**：爆炸会毁掉他人建筑，防线只用尖桩、路障、捕兽夹与守卫塔。
23. **会偷走玩家物品或损毁装备耐久的敌人词条**：与“失败不毁物品”冲突，精英词条只造成伤害与位移。
24. **玩家自建传送点列表与中继传送门**：削弱远行与物流，只留回家点与遗物罗盘（只指方向）。
25. **等离子炮等高爆发重武器与必杀量子刃**：战斗数值膨胀，近战只有剑、矛、刀、重劈刀与盾。
26. **全地图实时雷达与网页地图**：地图只记看见过的地表与洞穴，不透视，也不联网。
27. **作弊式功能（给物品、改时间天气、一键删除物品）**：配方查询只读，不是创造模式面板。
28. **推动实体的风扇与物品炮**：与升降台、传送带重叠，且会把玩家和物品弹出领地。
29. **每种颜色一整套预设方块**：用染色属性与涂料代替，避免成百个重复条目。
30. **任务与指南的游戏内编辑器**：内容由数据文件提供，玩家不在游戏里改任务与指南页。
31. **服务器运维功能（定时关服、备份、隐身、权限组聊天色）**：属于服务器管理，不是玩法。
32. **不可见光源块**：绕过光照规则，灯具必须是看得见的实物。
33. **起重机与操控式载具建造**：与区域建造器重叠，载具另有运输类设计。
34. **多条命与极限模式开关**：本项目死亡物品进遗物箱，没有命数。
35. **骑乘与召唤随从（含隐形随从）**：移动与战斗平衡由运输类与生物类负责。
36. **穿墙透视眼镜**：全息镜只读容器内容，不绕过权限，也不显示墙后生物。

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
