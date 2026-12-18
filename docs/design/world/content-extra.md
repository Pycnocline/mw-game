# 世界与采掘类 · 补充条目（查漏）

**状态**　提案，待维护者确认。关联任务 #161。本文是 [`content.md`](content.md) 的续篇，登记第二轮查漏后新增的条目。约定、档位写法、矩阵压缩写法与 `content.md` 一致。全部 id 均为**提议**，登记前须对 `assets/packs/default/blocks.json` 与物品表查重；与 `content.md` 已列 id、已登记 id 不重名。

查漏方法：把参考整合包里与世界、采掘相关的内容按类别（地形与群系、矿石、探测与采掘设备、远行与星球、秘境与试炼、防护与环境、载具、资源物品、装饰）逐类对照，只补 mw-game 玩法确实需要、且设计篇没有明确排除的部分。名称一律自拟。不补的部分列在 `content.md` 文末“有意不做”。

## 14. 地形、地貌与植物补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:slag_pool` | 熔渣池 | 2 | 远外域熔渣地貌的外观流体，不致伤，只阻挡放置与通行，可作热工原料的取样点。 | region-environments |
| `base:cave_moss` | 洞苔 | 0 | 溶洞内壁的发光苔，给地下探索提供微弱照明。 | terrain-generation |
| `base:glow_mushroom` | 发光菇 | 0 | 溶洞地面的小型光源，可采集带走当作应急照明。 | terrain-generation |
| `base:stalactite` | 钟乳石 | 0 | 溶洞顶部与底部的石柱，外观，标示洞穴走向。 | terrain-generation |
| `base:stone_banded` | 条带岩 | 0 | 中层岩层的外观变种，让深度带肉眼可辨，辅助判断露头所在层。 | terrain-generation |
| `base:sapling_{oak,birch,pine,steam}` | 树苗 | 0 | 与 `base:log` 及三种地貌带原木对应的树苗，让木材可再生，起步区不依赖天然林。 | biome-catalog |
| `base:flora_{meadow,heath,marsh,dune,frost,steam}` | 地貌带植物 | 0 | 六类地貌带各一种小型植物，纯外观，帮玩家从地表认出地貌带。 | biome-catalog |
| `base:flora_water_{lily,weed}` | 水生植物 | 0 | 浅水睡莲与水草，指示水深与水源，纯外观。 | terrain-generation |
| `base:region_surface_{near_spore,near_rime,far_ash,far_slag,deep_glow}` | 外域地貌带地表 | 1 | 五个外域地貌带的地表方块，与对应特产成对出现，近外域、远外域、深外域分别为档位 1、2、3。 | region-ore-tables |

## 15. 勘测、探测与采掘补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:survey_progress_panel` | 勘测进度面板 | 0 | 显示各区域已勘测矿床数与下一级远行舱图纸还差几处，勘测进度解锁图纸的反馈入口。 | region-access |
| `base:fluid_probe_t{1,2,3}` | 流体田探测器 | 1–3 | 范围 48、96、160 格；一级显示田的位置与种类，二级显示储量比例，三级显示初始储量与基础产率，读数写入勘测图层。 | underground-fluids |
| `base:ruin_compass` | 遗迹罗盘 | 0 | 指向 256 格内最近的塔基残标，找不到时不指向，只给方向不给层数。 | deep-ruins |
| `base:outcrop_{titanium,tungsten,iridium,reef_crystal,reef_slag}` | 外域露头 | 1 | 外域特产矿床的地表提示方块，让外域首次勘测同样从看见露头开始，档位 1 至 4。 | survey-map |
| `base:drill_power_port` | 钻机能量口 | 1 | 钻机接电的端口，设备越高级能量口等级越高，缺电时暂停并保留进度。 | ore |
| `base:rig_power_port` | 平台能量口 | 2 | 采掘平台接电，缺电时当前块进度保留，来电后继续。 | excavation-rig |
| `base:extractor_status_panel` | 萃取塔状态面板 | 6 | 列出已计入的矿床类型、各成分权重、介质剩余份数，未计入的类型提示缺什么勘测等级。 | remote-extractor |
| `base:ruin_archive_far` | 远域遗迹档案 | 0 | 第 3 层产出，读取后标出 1,024 至 2,048 格内 3 个矿床的位置与主矿。 | deep-ruins |
| `base:ruin_archive_deep` | 深层遗迹档案 | 0 | 第 4 层产出，读取后把 1 个矿床直接升到知识等级 2（完整成分）。 | deep-ruins |

## 16. 远行、轨道与跃迁补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:capsule_console` | 远行控制台 | 2 | 选择目的区域与信标，出发前显示往返燃料、载货份数与是否缺燃料返程。 | region-access |
| `base:cargo_fuel_port` | 货运发射台燃料口 | 4 | 货运发射台的燃料入口，缺燃料时该批货物不发射并提示缺多少。 | region-access |
| `base:station_nav_console` | 轨道站航行台 | 5 | 选择目标轨道位置，显示质量、总推力、每航段时间与燃料。 | mobile-stations |
| `base:station_permission_panel` | 停靠权限面板 | 5 | 设定谁能向轨道站发货或停靠：所有人、名单内、仅所有者，多人游戏中保护站内设施。 | mobile-stations |
| `base:station_window` | 站窗 | 5 | 透光的站体方块，计 1 点质量，外观。 | mobile-stations |
| `base:gate_access_panel` | 门禁面板 | 5 | 被叫端设定允许哪些地址来电，不在名单内的拨号被拒绝且主叫端不扣能量。 | gate-network |

## 17. 防护与环境补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:env_scanner` | 环境读数仪 | 2 | 手持，显示当前区域的温度带、气压与辐照，并算出当前装备的未防护等级。 | region-environments |
| `base:suit_headlamp` | 面罩灯 | 2 | 防护服的照明件，用于无光照的外域与深层溶洞，不占额度。 | region-environments |

## 18. 秘境与浮礁补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:realm_activator` | 入口激活件 | 3 | 放进秘境入口核心的一次性激活材料，由能级 3 配方制作，消耗后入口永久开启。 | gated-realm |
| `base:realm_map` | 秘境进度图 | 3 | 物品，显示六个封印区的位置、解封状态与各区试炼要求。 | gated-realm |
| `base:realm_trophy_{1,2,3,4,5,6}` | 解封纪念台 | 3 | 解封当刻出现在入口旁的外观台座，刻有解封时刻与达成的 300 秒累计量。 | gated-realm |
| `base:trial_record_panel` | 试炼纪录面板 | 3 | 显示该区历史最高的 300 秒窗口累计量，给玩家“把产线做得更稳”的目标。 | gated-realm |

## 19. 试验地块补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:plot_layer_{stone,dirt,sand,water}` | 地块地层预设 | 1 | 首次进入时可选的平地层材质，对应岩石、泥土、沙与浅水四种，便于测试对地表有要求的设备。 | pocket-plots |
| `base:plot_reset_switch` | 地块重置开关 | 1 | 清空地块内的设备并重新选择地层，不影响主世界与蓝图。 | pocket-plots |

## 20. 资源物品补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:item_specialty_{near_spore,near_rime,far_ash,far_slag,deep_glow,reef_crystal,reef_slag,reef_tundra}` | 外域特产采集物 | 1 | 八种外域特产方块对应的采集物，进配方时的实际物品，档位 1 至 4。 | region-ore-tables |
| `base:item_specialty_realm_{1,2,3,4,5,6}` | 封印区特产采集物 | 3 | 六个封印区特产的采集物，供各自的材料配方使用。 | gated-realm |

## 21. 载具补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:vehicle_rover_t{2,3}` | 外域探索车 | 2–3 | 近外域与远外域的地面载具，自带小型货箱；密封舱内可停放，不受环境额度外的限制，无坠落惩罚。 | region-access |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 14. 地形、地貌与植物补充 | 22 |
| 15. 勘测、探测与采掘补充 | 15 |
| 16. 远行、轨道与跃迁补充 | 6 |
| 17. 防护与环境补充 | 2 |
| 18. 秘境与浮礁补充 | 9 |
| 19. 试验地块补充 | 5 |
| 20. 资源物品补充 | 14 |
| 21. 载具补充 | 2 |
| **合计** | **75** |

与 `content.md` 的 441 项合计 516 项。总数按矩阵展开后计，同一 id 全文只出现一次。

## 相关文件

- 玩法循环与“有意不做”：见 [`content-loops.md`](content-loops.md) 与 `content.md` 文末。
- 封印区、矿团、流体表、气候表与遗迹战利品的提议：见 [`content-proposals.md`](content-proposals.md)。
- 逐个参考内容核对后的新增条目：见 [`content-added-a.md`](content-added-a.md)、[`content-added-b.md`](content-added-b.md)，对应循环见 [`content-loops-more.md`](content-loops-more.md)，核对结论、总数与新增“有意不做”见 [`content-coverage.md`](content-coverage.md)。
