# 工具与辅助 · 内容清单 · 建造、装饰与家具

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出建造工具、蓝图、方块变体、框架、装饰与家具、门、桥与栈道、走道、灯具与地面标线。对应篇目：`drawbridge`、`area-builder`、`builder-wand`、`blueprint-projection`、`block-variants`、`frame-blocks`、`shape-cutting`、`micro-tiles`、`display-furniture`、`animated-doors`、`catwalks`、`floodlights`、`floor-markings`。

**ID 约定**　`base:` 加小写下划线。外观是方块的属性而不是独立物品，外观值用 `base:look_方块_风格` 记录，只出现在“外观属性值”节，计入数据条目，不计入物品数。`{轴}` 展开轴见总览。

**档位含义**　建造器与灯具的档位是设备能级。装饰类用 `t0` 表示手工即可，`t1` 表示一级产线后才能批量生产。

## 建造工具（12 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:wand_{wood,copper,steel}` | {木/铜/钢}延展杖 | t0/t1/t3 | 一次放置 9 / 25 / 64 块，四向相连、同种方块；消耗手中方块，不耗耐久 | `builder-wand` |
| `base:area_builder_{l1,l2,l3}` | 区域建造器 {一/二/三}型 | t3/t4/t5 | 填充、清除、替换、复制、粘贴；区域上限 16 / 32 / 64 立方，每秒 20 / 80 / 320 块，每块耗 10 能量；一型在三级产线解锁，二、三型随四、五级产线出现（提议，见总览） | `area-builder` |
| `base:blueprint_sheet` | 空白蓝图 | t0 | 记录尺寸、方块表、每格编号与可选机器配置的文本蓝图 | `blueprint-projection` |
| `base:blueprint_scanner` | 蓝图扫描器 | t1 | 把选区保存成蓝图，带格式版本 | `blueprint-projection` |
| `base:projection_marker` | 投影标记 | t1 | 世界中的标记物，随存档保存，队伍共享；显示全部/当前层/仅错误 | `blueprint-projection` |
| `base:chisel` | 雕刻刀 | t0 | 滚轮切换外观，右键已放置方块改变外观，不耗材料与耐久 | `block-variants` |
| `base:measure_tape` | 卷尺 | t0 | 右键两点显示三向距离与体积，可在世界里留 60 秒虚线；不放置不消耗，用来规划蓝图与区域（补充） | `area-builder`、`blueprint-projection` |
| `base:blueprint_book` | 蓝图册 | t1 | 收纳最多 16 张蓝图并按名称切换，队伍共享时按原作者保留署名（补充） | `blueprint-projection` |

## 伸缩臂、信号与门锁（8 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:bridge_arm` | 伸缩臂 | t1 | 内置 1 格最多 64 块，每 250 毫秒放出或收回 1 格，只收回自己放出的方块 | `drawbridge` |
| `base:ignition_port` | 点火口 | t1 | 收到信号放出 5 秒火焰，不耗燃料 | `drawbridge` |
| `base:lever` | 拉杆 | t0 | 持续信号开关（补充：伸缩臂与门需要信号源） | `drawbridge`、`animated-doors` |
| `base:button` | 按钮 | t0 | 短脉冲信号（补充） | `animated-doors` |
| `base:pressure_plate_{wood,steel}` | {木/钢}压力板 | t0/t2 | 踩上触发信号，钢板只识别玩家（补充） | `animated-doors` |
| `base:door_lock` | 门锁 | t1 | 装在门、活板、大门或箱子上；绑定设置者与其队伍，持有对应钥匙或成员身份才能开；不在领地内也生效；爆炸与挖掘不受影响，由所有者用扳手拆下（补充，权限规则以领地篇为准） | `claims-and-homes`、`animated-doors` |
| `base:key` | 钥匙 | t1 | 与一把门锁配对，可在工作台复制；丢失后可在门锁处重置并作废旧钥匙（补充） | `claims-and-homes` |

## 基础建材与框架（16 条，其中 6 条首版不做）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:concrete` | 混凝土 | t1 | 新增的无色基础建材，作为外观系统的一个底（补充） | `block-variants` |
| `base:brick` | 砖 | t0 | 新增的黏土砖块，作为外观系统的一个底（补充） | `block-variants` |
| `base:ceramic_tile` | 瓷砖 | t1 | 新增的陶瓷基础建材，室内洁净风格的底，窑内烧制（补充） | `block-variants` |
| `base:glow_block` | 荧光块 | t1 | 不需供电的装饰光源，亮度 10，不可作为设备供电；用荧光粉合成，粉来自材料类（补充） | `floodlights`、`night-darkness` |
| `base:scaffold` | 脚手架 | t0 | 可攀爬、可站立的临时块；从顶部向上连续放置，空手挖一块整根收回，不返还以外的材料（补充） | `catwalks` |
| `base:frame_{slope,inner_corner,outer_corner,slab,stair}` | 框架 斜坡/内角/外角/半砖/楼梯 | t0 | 形状方块，物理属性取贴上的方块；挖下后返还框架与贴面各 1 个 | `frame-blocks` |
| `base:saw_bench` | 锯台（扩展） | t2 | 切出圆柱、拱、八角形状；首版不做 | `shape-cutting` |
| `base:shape_{cylinder_half,arch,octagon}` | 形状 半圆柱/拱/八角（扩展） | t2 | 锯台产物，1 块切出 2 个半圆柱，向下取整 | `shape-cutting` |
| `base:micro_chisel` | 微刀（扩展） | t3 | 把方块细分为 4×4×4 微格；需先有存档与渲染的决策记录 | `micro-tiles` |
| `base:micro_tile` | 微型方块（扩展） | t3 | 同材质小格合并存储 | `micro-tiles` |

## 外观属性值（数据条目）（52 条）

每个基础方块 4 至 8 种外观；挖下后回到基础方块。已登记的基础方块 stone、planks、glass、log、basalt 沿用原标识。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:look_stone_{brick,cobble,smooth,tile,chiseled,mossy,cracked,pillar}` | 石头外观 | — | 8 种 | `block-variants` |
| `base:look_planks_{board,parquet,herringbone,crate,lattice,weathered}` | 木板外观 | — | 6 种 | `block-variants` |
| `base:look_basalt_{polished,brick,tile,column,rough,ribbed}` | 玄武岩外观 | — | 6 种 | `block-variants` |
| `base:look_glass_{framed,tinted,pane,frosted}` | 玻璃外观 | — | 4 种 | `block-variants` |
| `base:look_log_{bark,stripped,ringed,beam}` | 原木外观 | — | 4 种 | `block-variants` |
| `base:look_concrete_{smooth,panel,grooved,hazard,riveted,tiled}` | 混凝土外观 | — | 6 种 | `block-variants` |
| `base:look_brick_{red,plain,herringbone,glazed,arched}` | 砖外观 | — | 5 种 | `block-variants` |
| `base:look_ceramic_{white,checker,mosaic,subway,glazed}` | 瓷砖外观 | — | 5 种（补充） | `block-variants` |
| `base:tint_{color8}` | 染色属性 {色} | — | 方块的染色属性，8 色，与外观正交；用涂色刷染混凝土、砖、瓷砖、木板、地毯，挖下后保留染色（补充） | `block-variants`、`floor-markings` |

## 展示与家具（15 条，另 8 条首版不做）

家具外观按材质，用上面的外观规则，不单列材质变体。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:display_rack` | 展示架 | t0 | 4 格容器，物品显示在架上，可被物流抽取 | `display-furniture` |
| `base:tool_rack` | 工具架 | t0 | 挂 4 件工具或武器，右键快速取放 | `display-furniture` |
| `base:notice_board` | 告示板 | t0 | 多行文字；I2 起可绑定一台设备显示状态摘要 | `display-furniture` |
| `base:table` | 桌子 | t0 | 装饰，台面可放小物件（补充） | `display-furniture` |
| `base:chair` | 椅子 | t0 | 可坐下，不改变重生点（补充） | `display-furniture` |
| `base:carpet_{color8}` | {色}地毯 | t0 | 8 色，不影响碰撞（补充） | `display-furniture` |
| `base:display_frame` | 展示框 | t0 | 贴墙放一件物品，可旋转，不被物流抽取；与展示架分工：框只看，架可存（补充） | `display-furniture` |
| `base:armor_stand` | 护甲架 | t0 | 摆一整套护甲与主手物品，右键整体换装，用来给护甲搭配留位（补充） | `display-furniture`、`modular-armor` |
| `base:banner_{color8}` | {色}旗帜（首版不做） | t0 | 8 色，挂墙装饰；队伍旗也不做，装饰用染色地毯与展示框代替 | `display-furniture` |

## 门、桥、栅栏与梯子（16 条）

门的开合是离散状态，规则层即时切换碰撞，动画只在客户端播放。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:door_{wood,steel}` | {木/钢}门 | t0/t2 | 普通单扇门；钢门需信号或钥匙（补充） | `animated-doors` |
| `base:hatch_{wood,steel}` | {木/钢}活板门 | t0/t2 | 地面或墙面的活板（补充） | `animated-doors` |
| `base:door_sliding` | 推拉门 | t1 | 离散开关，门内有实体则不关并提示受阻 | `animated-doors` |
| `base:door_shutter` | 卷帘门 | t1 | 宽门，卷帘动画仅客户端 | `animated-doors` |
| `base:gate_segment` | 大门模块 | t1 | 拼成宽 2 至 8、高 2 至 6 的大门，整体作为一个结构 | `animated-doors` |
| `base:door_gate_controller` | 大门控制器 | t1 | 检测门框并统一开合 | `animated-doors` |
| `base:boardwalk_plank` | 栈道板 | t0 | 贴崖壁的木栈道，不加移速（补充） | `catwalks` |
| `base:rope_bridge` | 绳桥 | t0 | 由绳与木板组成的悬索桥，可踩可摇晃（补充） | `catwalks` |
| `base:fence_{wood,steel}` | {木/钢}栅栏 | t0/t2 | 高度 1.5 格，不能跳过，自动连接相邻栅栏与墙体；钢栅栏透视（补充） | `catwalks` |
| `base:fence_gate_{wood,steel}` | {木/钢}栅栏门 | t0/t2 | 嵌在栅栏中的小门，规则同普通门（补充） | `animated-doors` |
| `base:ladder_wood` | 木梯 | t0 | 贴墙梯子，可连续向上放置（补充） | `catwalks` |
| `base:rope_ladder` | 绳梯 | t0 | 从上方悬垂，空手或扳手点最下端整根收回；崖壁与洞穴下降用（补充） | `catwalks` |

## 走道、护栏与梯架（12 条）

网格走道薄板高度四分之一格，下方可放管线与线缆，可透视下方。不提供移速加成。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catwalk_{iron,steel,titanium}` | {铁/钢/钛}网格走道 | t1/t3/t4 | 薄板方块 | `catwalks` |
| `base:catwalk_rail_{iron,steel,titanium}` | {铁/钢/钛}护栏 | t1/t3/t4 | 按相邻走道自动连接，扳手可切单边 | `catwalks` |
| `base:catwalk_ladder_{iron,steel,titanium}` | {铁/钢/钛}梯架 | t1/t3/t4 | 可和走道相连的梯子 | `catwalks` |
| `base:catwalk_stair_{iron,steel,titanium}` | {铁/钢/钛}走道楼梯 | t1/t3/t4 | 连接上下层走道（补充） | `catwalks` |

## 灯具与指示（9 条）

光照写入区块光照层，不放隐形方块，断电即移除。敌对生物只在亮度不超过 3 的方块上生成。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:torch` | 火把（已有） | t0 | 点光源，无需供电 | `night-darkness` |
| `base:lantern` | 提灯 | t0 | 可放置、可手持的点光源（补充） | `night-darkness` |
| `base:lens` | 镜片 | t1 | 探照灯、守卫塔的光学部件，由玻璃磨制 | `floodlights`、`base-turrets` |
| `base:lamp_bulb` | 灯泡 | t1 | 吸顶灯、壁灯、路灯的发光部件 | `floodlights` |
| `base:ceiling_lamp` | 吸顶灯 | t1 | 每秒耗 1 能量，亮度 15 的点光源 | `floodlights` |
| `base:indicator_lamp` | 指示灯 | t1 | 绿、黄、红三态，跟随邻接信号或设备状态（正常、告警、故障），不耗能，亮度 5；用来在工厂里一眼看出哪台出问题（补充） | `floodlights`、`look-at-info` |
| `base:lamp_post` | 路灯 | t1 | 室外立柱灯（补充） | `floodlights` |
| `base:strip_light` | 灯带 | t1 | 沿走道和管线铺设的线状光源（补充） | `floodlights` |
| `base:floodlight` | 探照灯 | t2 | 每秒耗 5 能量，沿朝向照亮 32 格长、3×3 截面 | `floodlights` |

## 地面标线、涂装与路牌（33 条）

贴花是方块面的属性，挖掉方块即消失，不返还涂料；首版不做自由文字。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:spray_can` | 喷涂罐 | t1 | 画贴花，每次耗 1 点涂料 | `floor-markings` |
| `base:paint_{color8}` | {色}涂料 | t1 | 8 色，一级产线可生产 | `floor-markings` |
| `base:decal_{line,corner,arrow,hatch}` | 贴花 直线/转角/箭头/斜纹 | — | 数据条目：贴花图案 | `floor-markings` |
| `base:decal_digit_{0,1,2,3,4,5,6,7,8,9}` | 贴花数字 0 至 9 | — | 数据条目：数字贴花 | `floor-markings` |
| `base:decal_{dashed,double,hazard}` | 贴花 虚线/双线/警示条 | — | 数据条目：道路与区域划分（补充） | `floor-markings` |
| `base:decal_symbol_{warning,power,fluid,exit}` | 贴花符号 警告/电力/流体/出口 | — | 数据条目：安全标识，贴在设备周围的地面或墙上（补充） | `floor-markings` |
| `base:scraper` | 刮刀 | t1 | 清除贴花，不返还涂料，不伤方块（补充） | `floor-markings` |
| `base:brush_paint` | 涂色刷 | t1 | 给方块染色（染色属性 `base:tint_{color8}`），每次耗 1 点涂料，可连续刷同种方块（补充） | `block-variants`、`floor-markings` |
| `base:signpost` | 路牌 | t0 | 立在地面的指路牌，三行文字加一个箭头方向，箭头可指向某个路标；队伍可见（补充） | `map-waypoints`、`display-furniture` |

## 隐含项与交界

1. 门锁与钥匙若要做，归 `claims-and-homes.md` 的权限规则，这里只留钢门的信号开启。
2. 信号源（拉杆、按钮、压力板）与线缆网络的交界留给电力与逻辑类，这里只放最简单的三件，保证伸缩臂和门能独立使用。
3. 扩展项（锯台、形状、微刀、微型方块）按设计稿首版不做，只占条目，不进首版数量。
4. 混凝土、砖、瓷砖是新增基础建材，若材料类已有同名标识应合并。
5. 荧光块的荧光粉、门锁的钥匙坯金属等原料归材料类。
6. 已删除的补充项：壁灯（吸顶灯可贴任意面）、凳子、书架、柜子、花盆（与椅子、桌子、展示架、箱子重复）。队伍旗与旗帜首版不做。
