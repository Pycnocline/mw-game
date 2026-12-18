# 世界与采掘类 · 覆盖核对补充条目（二）

**状态**　提案，待维护者确认。关联任务 #205。本文是 [`content-added-a.md`](content-added-a.md) 的续篇，登记第 26 至 30 节。约定、档位写法与矩阵压缩写法与前几份清单一致，全部 id 均为**提议**，与已登记 id 不重名。名称一律自拟。

## 26. 地表、喷口与营地屏蔽

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:surface_vent_{near,far,deep}` | 地表喷口 | 1–3 | 近、远、深外域地表上的天然喷口，分别喷出卤水、地热水、深外域特有流体；产率固定，不衰减，不致伤。 | underground-fluids |
| `base:vent_cap` | 喷口集气罩 | 1 | 盖在喷口上，把喷出的流体接入管道或便携流体罐；每 10 秒 1 份，不计入流体田的设备编号结算。 | underground-fluids |
| `base:mud` | 泥浆 | 0 | 湿地低洼处的地表，行走减速但不致伤也不会困住玩家；挖起得黏土，是黏土的第二个来源。 | terrain-generation |
| `base:stalagmite` | 石笋 | 0 | 溶洞地面的石柱，与钟乳石成对，外观，标示洞穴走向。 | terrain-generation |
| `base:hab_shield_field_t{3,4}` | 屏蔽场发生器 | 3–4 | 在半径 8、16 格的露天范围内抵消辐照 1 级、2 级，让营地不必整体封成密封舱；耗电，断电时停止并提示。 | region-environments |
| `base:hab_shield_field_pylon` | 屏蔽场立柱 | 3 | 屏蔽场的边界标示件，每根把范围向外扩 2 格，最多 4 根。 | region-environments |

- **喷口产出（提议）。** 近外域喷口为 `base:fluid_brine`，远外域为 `base:fluid_geothermal`，深外域为 `base:fluid_noble_deep`；每 10 秒 1 份，是低成本的第一批外域流体来源，量小，不能替代流体田。
- **屏蔽场范围（提议）。** 一级覆盖辐照 1 级，二级覆盖辐照 1 至 2 级；辐照 3 级的深外域仍需密封舱或屏蔽层，数值评审时再调。

## 27. 浮礁、秘境与跃迁门补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:reef_core_{crystal,slag,tundra}` | 浮礁核心 | 4 | 每座浮礁的中心方块，决定该礁主题、特产种类与能量簇位置；不可破坏，周围 4 格内不可放置大型设备。 | frontier-islands |
| `base:reef_core_gauge` | 礁核读数仪 | 4 | 显示所在浮礁的主题、半径、特产与能量簇的容量及恢复速率。 | frontier-islands |
| `base:realm_pedestal` | 秘境展示台 | 3 | 放置各区精炼品或特产采集物的陈列台，显示来源区编号与数量，纯展示。 | gated-realm |
| `base:realm_progress_stele` | 解封进度碑 | 3 | 立在秘境入口旁，以六枚刻面显示各区已解封与未解封，随解封逐面点亮。 | gated-realm |
| `base:gate_core_crystal` | 门核心晶体 | 5 | 门框架的必需件，由门格材料与外域特产合成；缺失时框架只显示轮廓。 | gate-network |
| `base:gate_dial_crystal` | 拨号晶体 | 5 | 门控制器的必需件，决定可存多少条地址（建议 12 条），升级只增加条数。 | gate-network |
| `base:gate_address_card` | 地址卡 | 5 | 记录一个门地址的物品，可复制，交给他人即可写入其地址簿；是否允许在多人游戏中使用见设计篇待确认。 | gate-network |
| `base:gate_signal_port` | 门信号口 | 5 | 输出“通道开启、来电、关闭”三种信号给自动化，不能由它拨号或改规则。 | gate-network |
| `base:gate_base_camo` | 门底座伪装件 | 5 | 底座贴图可替换成任意本类建材，纯外观。 | gate-network |

## 28. 试验地块环境定制

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:plot_sky_panel` | 地块天空面板 | 1 | 选择地块的天空外观（本土昼空、外域昏空、星空）与星光亮度，只改观感，不改任何设备规则。 | pocket-plots |
| `base:plot_weather_panel` | 地块天气面板 | 1 | 切换晴、雨、雪三种天气，用来测试对天气敏感的设备；天气不影响地块外。 | pocket-plots |
| `base:plot_center_marker` | 地块中心标记 | 1 | 在地块中心放一个方向标，便于对齐蓝图的朝向与原点。 | pocket-plots |
| `base:plot_layer_editor` | 地层编辑台 | 1 | 自定义地块的地层顺序与厚度（最多 8 层），只允许本类已登记的基础方块；保存为预设。 | pocket-plots |
| `base:plot_preset_table` | 地块预设台 | 1 | 保存、读取地层与环境的整套预设，预设可随蓝图一起导出。 | pocket-plots |
| `base:plot_void_switch` | 空域模式开关 | 1 | 把地块切成无地表的空域，只留边界，用于测试悬空与轨道类设备。 | pocket-plots |
| `base:plot_door_relink` | 地块门重连器 | 1 | 地块门被拆除后，在新位置重新连回原地块，不会丢失地块内容。 | pocket-plots |

## 29. 里程碑奖杯（沿用工具类奖杯规则）

奖杯的底座、显示规则与“不提供属性加成”沿用工具类的奖杯设计（`../tools/trophies.md`），这里只登记与世界、采掘相关的里程碑条目。每个奖杯在首次达成时发放，不会重复，也不会因玩家后来拆除设备而收回。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:trophy_world_first_drill` | 首台矿根钻机奖杯 | 1 | 首次让矿根钻机连续运转 10 分钟。 | survey-map |
| `base:trophy_world_first_rig` | 首次平台采掘奖杯 | 2 | 首次用采掘平台把一层矿体清空并回填。 | excavation-rig |
| `base:trophy_world_first_pump` | 首块流体田奖杯 | 1 | 首次从流体田连续抽取满一个衰减周期。 | underground-fluids |
| `base:trophy_world_first_capsule` | 首次远行奖杯 | 2 | 首次抵达任意外域并平安返回。 | region-access |
| `base:trophy_world_first_station` | 首座轨道站奖杯 | 5 | 首次让轨道站完成一个航段。 | mobile-stations |
| `base:trophy_world_first_gate` | 首次跃迁通行奖杯 | 5 | 首次通过两端自建的跃迁门。 | gate-network |
| `base:trophy_world_first_reef` | 首次登礁奖杯 | 4 | 首次抵达浮礁带并在礁上立起一台设备。 | frontier-islands |
| `base:trophy_world_realm_first` | 首个封印区解封奖杯 | 3 | 首个封印区的试炼达成。 | gated-realm |
| `base:trophy_world_realm_all` | 六区全部解封奖杯 | 3 | 六个封印区全部解封，底座显示六个达成时刻。 | gated-realm |
| `base:trophy_world_ruin_deep` | 深层遗迹奖杯 | 3 | 首次打开遗迹第 4 层封门并取出档案。 | deep-ruins |
| `base:trophy_world_first_extractor` | 首次远程萃取奖杯 | 6 | 萃取塔首次完成一次产出并入库。 | remote-extractor |
| `base:trophy_world_first_lift` | 首次升降塔采集奖杯 | 7 | 升降塔首次完成一趟往返并带回矿块。 | orbital-mining |

## 30. 地形地标与植被补充

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:crag_rock` | 峭岩 | 0 | 崖壁与峡谷壁的外观岩层，与岩块并列，挖起得岩块；让崖面层次分明。 | terrain-generation |
| `base:hardpan` | 硬土层 | 0 | 干草原与赤砂带地表下的板结土层，挖掘较慢，破碎得泥土。 | biome-catalog |
| `base:flora_{cattail,kelp,leaf_pile}` | 水岸与林地植被 | 0 | 香蒲、水下藻与落叶堆三种纯外观植被，分别指示浅水河岸、深水与成熟林地。 | terrain-generation |
| `base:landmark_{boulder,spire,arch}` | 地标岩 | 0 | 巨石、石针、石拱三种大型自然地标，生成在台地与峡谷，不可开采，供玩家远眺时辨认方位。 | terrain-generation |
| `base:cave_crystal` | 洞晶 | 1 | 溶洞内壁的发光晶体，可采集后当作微光照明，不进配方。 | terrain-generation |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 26. 地表、喷口与营地屏蔽 | 9 |
| 27. 浮礁、秘境与跃迁门补充 | 14 |
| 28. 试验地块环境定制 | 7 |
| 29. 里程碑奖杯 | 12 |
| 30. 地形地标与植被补充 | 9 |
| **合计（本文件）** | **48** |

计数按矩阵展开，同一 id 全文只出现一次。与 [`content-added-a.md`](content-added-a.md) 合计的总数与逐项核对见 [`content-coverage.md`](content-coverage.md)。
