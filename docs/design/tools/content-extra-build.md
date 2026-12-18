# 工具与辅助 · 内容清单 · 第三轮补充（建造、装饰与灯具）

**状态**　提案，待维护者确认。关联 Issue #205。

约定同 `content-extra-gear.md`。本文件补充建造工具的升级与模式、方块外观与新增基础建材、信号与感应件、门与走道、灯具与地面标记。

## 区域建造器、延展杖与蓝图（补充 15 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:area_upgrade_blank` | 空白升级件 | t3 | 区域建造器的升级件底料，与目标升级同合成；每台最多装 2 件（补充） | `area-builder` |
| `base:area_upgrade_rate` | 增速升级件 | t4 | 每秒放置速率翻倍，耗电不变（单块耗能不变，总耗电随速率提高）（补充） | `area-builder` |
| `base:area_upgrade_saving` | 节能升级件 | t4 | 每块耗能减半，两件增速与节能互不冲突（补充） | `area-builder` |
| `base:area_link` | 取料接口件 | t3 | 让区域建造器连接联网存储取料与退料；不装时只用背包（补充） | `area-builder` |
| `base:ui_area_mode_move` | 区域建造器移动模式 | — | 数据条目：把选区整体搬到另一处，原处同步清除、新处同步放置，两侧都计入撤销与能量 | `area-builder` |
| `base:ui_area_mode_route` | 区域建造器铺线模式 | — | 数据条目：沿选定路径铺设线缆、管道、导轨，转角自动取合适形状，缺料时停在当前位置 | `area-builder` |
| `base:ui_wand_axis_lock` | 延展杖轴向锁定 | — | 数据条目：锁定南北、东西、水平或竖直方向，避免一次铺到不想要的面 | `builder-wand` |
| `base:ui_wand_fluid_mode` | 延展杖流体模式 | — | 数据条目：切换“遇流体停止”与“穿过流体”两种；穿过时只放置在静止的水面下方 | `builder-wand` |
| `base:ui_wand_undo` | 延展杖撤销 | — | 数据条目：撤销最近一次放置，返还材料；联机时只撤销自己的放置 | `builder-wand` |
| `base:ui_blueprint_transform` | 蓝图旋转与翻转 | — | 数据条目：投影时可按 90 度旋转、左右翻转、整体平移，机器朝向跟着换算 | `blueprint-projection` |
| `base:ui_blueprint_materials` | 蓝图材料清单 | — | 数据条目：按“需要 / 已放置 / 背包中有 / 仓库中有”四列列出，可导出为采购清单交给配方查询 | `blueprint-projection` |
| `base:ui_blueprint_selection` | 蓝图选区保存 | — | 数据条目：用两个标记框选，带名称保存为蓝图，可覆盖或另存 | `blueprint-projection` |
| `base:ui_blueprint_unload` | 蓝图卸载 | — | 数据条目：卸载当前投影并保留位置记录，下次加载可回到同一处 | `blueprint-projection` |
| `base:ui_blueprint_showhide` | 蓝图显隐与透明度 | — | 数据条目：投影的显隐、透明度与高亮缺失方块三项设置，保存在本地不改世界 | `blueprint-projection` |
| `base:surveyor_stake` | 测绘桩 | t0 | 地面小桩，用于标出区域边角；两桩之间显示虚线框，可直接作为区域建造器与蓝图的选区（补充） | `area-builder`、`blueprint-projection` |

## 方块外观与基础建材（补充 42 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:metal_block` | 金属块 | t2 | 新增的金属基础建材，工业风格的底，挖下后回到基础块（补充） | `block-variants` |
| `base:marble` | 大理石 | t2 | 新增的浅色石材基础建材，由石材类加工产出（补充） | `block-variants` |
| `base:look_metal_{plate,rivet,grate,vent,ribbed,diamond}` | 金属外观 平板/铆钉/格栅/通风/肋条/菱纹 | — | 数据条目，共 6 条 | `block-variants` |
| `base:look_marble_{polished,brick,pillar,tile,carved}` | 大理石外观 磨光/砖/柱/瓷/雕花 | — | 数据条目，共 5 条 | `block-variants` |
| `base:look_sand_{smooth,brick,pillar,carved}` | 沙石外观 平滑/砖/柱/雕花 | — | 数据条目，共 4 条，底为已有沙块 | `block-variants` |
| `base:look_dirt_{packed,brick,tile}` | 泥土外观 夯实/土砖/铺地 | — | 数据条目，共 3 条，底为已有泥土块 | `block-variants` |
| `base:look_stone_{pitted,fluted,runic,inlay}` | 石头外观 蜂窝/槽纹/符文/镶嵌 | — | 数据条目，共 4 条，补入已有石头外观组 | `block-variants` |
| `base:glow_brush` | 荧光刷 | t2 | 给方块涂上“发光”属性，亮度 6，只改亮度，不带颜色；用刮刀去掉 | `block-variants`、`floodlights` |
| `base:frame_layer` | 分层方块 | t0 | 框架方块的一种：1 至 8 层可调厚度，右键层数加一，贴面规则同框架 | `frame-blocks` |
| `base:frame_tool` | 框架槌 | t0 | 在框架上切换形态、拆下贴面、复制贴面；一件工具覆盖所有框架操作 | `frame-blocks` |
| `base:frame_overlay_{snow,vine,moss}` | 覆面 雪/藤/苔 | — | 数据条目，共 3 条：框架顶面可叠的覆盖，不改变物理属性 | `frame-blocks` |
| `base:safe` | 保险箱 | t2 | 27 格并自带锁，有“只进、只出、禁自动化”三档自动化开关；所有者与队伍成员可开（补充） | `utility-blocks`、`claims-and-homes` |
| `base:picture_frame` | 画框 | t0 | 嵌入固定图案或一张地图，5 种边框外观，墙面与立面都能挂 | `display-furniture` |
| `base:map_frame` | 地图框 | t1 | 挂上地图后自动随探索更新，不用手持；整面墙拼成总览 | `display-furniture`、`map-waypoints` |
| `base:curtain` | 布帘 | t0 | 可染 8 色，右键开合；开合不影响视线以外的物理（补充） | `animated-doors` |
| `base:clock_block` | 定时器 | t1 | 每隔设定秒数输出一次脉冲或持续信号；可选 1 至 600 秒（补充） | `animated-doors`、`drawbridge` |
| `base:desk_bell` | 门铃 | t0 | 按一下发出声响并输出短脉冲，用于宝库与基地门口（补充） | `utility-blocks` |
| `base:target_block` | 靶块 | t0 | 被击中输出信号并显示命中次数；用于训练与机关（补充） | `misc-gadgets` |
| `base:ui_plate_trigger` | 压力板触发对象 | — | 数据条目：压力板可选“只认玩家 / 只认敌对 / 只认动物 / 全部” | `animated-doors` |
| `base:look_concrete_{asphalt,paving}` | 混凝土外观 沥青/铺路 | — | 数据条目，共 2 条：路面外观，用于路与停车区（补充） | `block-variants` |
| `base:look_glass_paneled` | 玻璃外观 窗格 | — | 数据条目：补入已有玻璃外观组，共 1 条 | `block-variants` |
| `base:look_planks_tiled` | 木板外观 方格 | — | 数据条目：补入已有木板外观组，共 1 条 | `block-variants` |

## 信号、感应与门（补充 14 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:daylight_sensor` | 日照传感器 | t1 | 白天输出信号，夜晚相反，可翻转；用于夜间自动亮灯（补充） | `night-darkness`、`floodlights` |
| `base:moon_sensor` | 月相传感器 | t2 | 按月相输出 1 至 8 档强度信号，夜间灯光与守卫联动（补充） | `night-darkness` |
| `base:player_sensor` | 玩家感应器 | t1 | 半径内有玩家时输出信号，可限定队伍成员；自动门的触发源（补充） | `animated-doors`、`claims-and-homes` |
| `base:wireless_lever` | 无线拉杆 | t3 | 与同一领地内一根配对拉杆同步状态，免去走线（补充） | `animated-doors` |
| `base:phase_frame` | 隐现框 | t3 | 收到信号时变为可穿过的透明态，信号撤去恢复；用于机关门与宝库隔墙（补充） | `animated-doors`、`puzzle-vaults` |
| `base:door_bars` | 栅栏门 | t2 | 钢制栅栏门，隔开但不挡视线，可上锁（补充） | `animated-doors` |
| `base:door_saloon` | 摆门 | t0 | 半高双开摆门，推过即开，不接信号（补充） | `animated-doors` |
| `base:door_airlock` | 气密门 | t3 | 一对联锁门：一扇开着时另一扇锁住，用于净化车间与宝库入口（补充） | `animated-doors` |
| `base:catwalk_wood` | 木走道 | t0 | 木框走道，早期搭桥与栈道用 | `catwalks` |
| `base:catwalk_glass` | 玻璃走道 | t2 | 可透视的走道，装饰与观察窗用 | `catwalks` |
| `base:catwalk_cable` | 支索 | t1 | 从走道端部向地面斜拉，装饰兼提示承重，可从走道一端放出 | `catwalks` |
| `base:fluid_gauge` | 液位显示板 | t1 | 贴在罐旁的墙板，显示相邻罐的存量与流向；只读 | `utility-blocks` |
| `base:pedometer` | 计步器 | t0 | 手持显示累计步数与当前速度，写入个人统计 | `misc-gadgets` |
| `base:heal_pad` | 疗养垫 | t3 | 站上去按电量缓慢恢复血量，被攻击即中断，不改战斗数值（补充） | `utility-blocks` |

## 灯具与地面标记（补充 20 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:filament` | 灯丝 | t1 | 灯泡的核心部件，由细线材拉丝烧成；灯泡配方改为灯丝加玻璃壳（补充） | `floodlights` |
| `base:mantle` | 灯纱罩 | t1 | 燃料灯的发光罩，耗损后更换（补充） | `floodlights` |
| `base:floodlight_fuel` | 燃料探照灯 | t1 | 不耗电，罐内燃料烧完熄灭，早期和停电时备用；亮度低于电动型（补充） | `floodlights` |
| `base:fluorescent_{tube,panel}` | 荧光灯 灯管/灯板 | t2 | 室内顶灯两款，省电、均匀；与吸顶灯同槽位规则，共 2 条（补充） | `floodlights` |
| `base:grow_lamp` | 植物生长灯 | t3 | 为室内植物提供与白天等效的光照，耗电；农业类读取其亮度（补充） | `floodlights` |
| `base:uv_lamp` | 紫外灯 | t2 | 照亮紫外涂料写的标记，宝库与基地暗号用（补充） | `floodlights`、`puzzle-vaults` |
| `base:paint_uv` | 紫外涂料 | t2 | 平时不可见的涂料，只在紫外灯下显现（补充） | `floor-markings` |
| `base:ui_floodlight_mode` | 探照灯模式 | — | 数据条目：直射 / 窄锥 / 宽锥，及信号反相开关 | `floodlights` |
| `base:chalk` | 粉笔 | t0 | 在地面或墙面画临时标记，两分钟后褪去，不占贴花槽，不消耗涂料（补充） | `floor-markings` |
| `base:decal_{cross4,tee,end,edge,square,lane,stripes}` | 贴花 十字路口/丁字路口/尽头/边线/方框/车道/条纹 | — | 数据条目，共 7 条，补入已有贴花组 | `floor-markings` |
| `base:decal_symbol_{no_entry,no_step}` | 贴花符号 禁入/禁踏 | — | 数据条目，共 2 条 | `floor-markings` |
| `base:ui_decal_layout` | 贴花对齐 | — | 数据条目：沿已有贴花自动对齐与续接，连续铺线时转角自动换形状 | `floor-markings` |

## 隐含项与交界

1. 新增基础建材（金属块、大理石）不挂外观以外的属性，原料由矿物与材料类产出。
2. 增速与节能升级件只改区域建造器参数，不改变总览第 7 项的档位提议。
3. 信号元件（日照、月相、玩家感应、定时器、无线拉杆）只是简单信号源，复杂逻辑归电力类。
4. 疗养垫的恢复速度与电耗待评审，保持与动力服急救注射器不同的节奏（慢而稳）。
5. 容器标签牌已在物流类以名牌登记，本类不重复；展示用途沿用同一方块。
6. 紫外涂料与紫外灯是线索玩法，不影响主线；不写任何必需的紫外线索。

