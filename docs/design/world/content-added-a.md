# 世界与采掘类 · 覆盖核对补充条目（一）

**状态**　提案，待维护者确认。关联任务 #205。本文是 [`content.md`](content.md) 与 [`content-extra.md`](content-extra.md) 的续篇，登记逐个参考内容列表核对后新增的条目，第 22 至 25 节；第 26 至 31 节见 [`content-added-b.md`](content-added-b.md)。约定、档位写法与矩阵压缩写法与前两份清单一致，全部 id 均为**提议**，与已登记 id 不重名。名称一律自拟。

## 22. 远行装配与星图

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:region_map_panel` | 区域星图面板 | 2 | 列出全部已知区域，显示通行等级、温度带、气压、辐照、航段数与勘测进度；选中后把目的区域写入远行控制台。 | region-access |
| `base:capsule_workbench` | 远行舱装配台 | 2 | 把壳体、核心、燃料仓、货舱四类组件装配成整舱；缺哪一件、差哪一级，界面逐项列出。 | region-access |
| `base:capsule_fuel_loader` | 远行舱加注机 | 2 | 贴着发射台放置，把管道里的燃料与氧化剂按航段数装入舱内；缺哪一种、缺多少直接写在界面上。 | region-access |
| `base:capsule_cargo_{loader,unloader}` | 货舱装载机与卸载机 | 2 | 在发射台旁，把物流送来的货物装入舱内货舱，或把落地后的货物卸回物流；舱满、空舱、无目标分别给出提示。 | region-access |
| `base:item_fluid_canister` | 便携流体罐 | 1 | 手持，容量 100 份，可从手动泵、喷口集气罩灌装，也可倒入加注机与探索车；只负责手搬，批量运输仍用管道。 | underground-fluids |
| `base:landing_flag` | 着陆旗 | 2 | 首次抵达某区域时自动立在默认着陆点，同时在勘测图层上点亮该区域的到达标记；纯标记，不影响生产与通行。 | region-access |
| `base:rover_part_{chassis,wheel,cargo_box}` | 探索车部件 | 2 | 地面载具的底盘、轮组、货箱三类组件，在装配台合成整车；车型档位由底盘决定。 | region-access |
| `base:rover_refuel_pad` | 探索车补给垫 | 2 | 车辆停放其上时补充燃料与电量；没有补给时车辆照常停放，不会被困。 | region-access |

## 23. 轨道站、升降塔与气态抽吸

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:station_mass_scale` | 站体称重台 | 5 | 显示正上方方块的质量，用来在动工前估算整站质量与推力是否够用。 | mobile-stations |
| `base:station_config_terminal` | 站务终端 | 5 | 给轨道站命名、选择在星图上的图标与颜色，并与停靠权限面板共用同一份名单。 | mobile-stations |
| `base:station_siphon_t{1,2}` | 气态抽吸器 | 6–7 | 只能装在位于气态天体轨道位的站上，按设定深度持续抽取流体；一、二级耗能不同，同一深度产率相同。 | orbital-mining |
| `base:station_siphon_pipe` | 抽吸管段 | 6 | 抽吸器向下放的管段，每个深度需要 4 段，不足时抽吸器不开工并提示缺几段。 | orbital-mining |
| `base:station_siphon_casing` | 抽吸外壳 | 6 | 抽吸器的结构外壳，决定可接的流体口数量。 | orbital-mining |
| `base:siphon_depth_panel` | 抽吸深度面板 | 6 | 设定深度 1 至 4，并直接列出每个深度对应的流体与每周期产量，不用查外部资料。 | orbital-mining |
| `base:lift_motor_t{1,2,3}` | 升降塔电机 | 7 | 决定可挂模块数量（4、8、12）与模块等级上限，电机等级不够时模块槽灰显并提示需要哪一级。 | orbital-mining |
| `base:lift_cable` | 升降塔缆 | 7 | 连接轨道配重与地面塔基的结构段，缺段时塔体不成形。 | orbital-mining |
| `base:lift_casing_{base,support,inner}` | 升降塔外壳 | 7 | 塔基、支撑、内构三种结构外壳，是塔体成形检查的必需件。 | orbital-mining |
| `base:lift_filter_panel` | 矿团筛选板 | 7 | 白名单或黑名单选择候选矿团类型，被排除的类型不进入轮询序列，序列位置清零。 | orbital-mining |
| `base:lift_booster_port` | 增益口 | 7 | 投入定向介质以提高每趟带回量；增益数值待评审，不改变平滑加权轮询的次序规则。 | orbital-mining |
| `base:lift_drone_dock` | 无人机仓 | 7 | 存放采集无人机，显示在途、在仓、待补的数量，耗尽时提示缺几架。 | orbital-mining |
| `base:extractor_filter_panel` | 萃取塔筛选板 | 6 | 白名单或黑名单选择只产哪些矿种，被排除的矿种不占序列位置；规则与升降塔筛选板一致。 | remote-extractor |

- **气态天体轨道位（提议）。** 区域数据可给某个轨道位加“气态”标记，只有这样的位置才允许装抽吸器。建议远外域与深外域各一个。
- **抽吸深度与流体（提议）。** 深度 1 为 `base:fluid_gas`，深度 2 为 `base:fluid_noble_near`，深度 3 为 `base:fluid_noble_far`，深度 4 为 `base:fluid_noble_deep`。每周期产量取 400 份起，随深度翻倍，评审时再调。
- **电机与模块槽（提议）。** 一、二、三级电机依次开放 4、8、12 个模块槽；模块等级上限等于电机等级加 1，最高为 3。

## 24. 采掘工具与小型采矿机

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:miner_tunnel_t{1,2,3}` | 隧道采矿机 | 1–3 | 沿设定方向按固定节拍向前掘进一条小隧道，只采矿体与零散矿点，一、二、三级每块 4、2、1 秒；缺电暂停并保留进度。 | excavation-rig |
| `base:miner_tunnel_mount` | 采矿机底座 | 1 | 隧道采矿机的固定件，决定朝向与起点，输出口在此。 | excavation-rig |
| `base:tool_probe_rod` | 探岩杆 | 0 | 点击岩块，提示该方向 3 格内有水、空洞或矿体；不写入知识等级，只用于挖隧道时避让。 | survey-map |
| `base:tool_rock_saw_t{1,2,3}` | 岩块切锯 | 1–3 | 完整采下整块岩体而不碎成碎石，用于造景；一、二、三级分别能切浅层、中层、深层岩。 | terrain-generation |
| `base:tool_sickle_t{0,1,2}` | 镰刀 | 0–2 | 一次割取 3 × 3 范围内的植物特产与芦苇，档位越高越不易损耗；晶簇类特产不受影响。 | biome-catalog |
| `base:biome_compass` | 地貌带罗盘 | 0 | 先选一个已见过的地貌带，指针指向最近的该带，找不到时不指向；保底检查失败时给出方向。 | biome-catalog |
| `base:biome_guide` | 地貌带图鉴 | 0 | 物品，列出全部地貌带、气候格、特产与已发现状态；未发现的条目只显示气候格。 | biome-catalog |

## 25. 勘测图层整理

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | :-: | --- | --- |
| `base:survey_waypoint` | 勘测路标 | 0 | 在图层上给矿床、流体田或遗迹放一个路标，再次点击切换显示，路标随图层合并；不改变知识等级。 | survey-map |
| `base:survey_filter_panel` | 图层筛选面板 | 0 | 按矿种或流体种类高亮图层，其余淡化，可同时选几种；选择只存在本机界面里，不影响共享。 | survey-map |
| `base:survey_depleted_mark` | 采空标记 | 0 | 矿床剩余块数读到 0 时自动在图层上标为已采空并淡化，避免玩家反复赶往同一处；玩家可手动取消。 | survey-map |
| `base:survey_layer_reset` | 图层清除开关 | 0 | 清除自己的勘测图层并重新开始，需要二次确认；队伍已合并的部分不受影响，且明确提示。 | survey-map |
| `base:ruin_map_item` | 遗迹层图 | 0 | 读取后显示该遗迹当前层的格局与封门位置，不显示箱内物品；每层各一张，由该层档案附带。 | deep-ruins |
| `base:ruin_hidden_door` | 遗迹暗门 | 0 | 遗迹第 2 层以下墙面里的隐藏短路，外观与遗迹砖相近，用探岩杆点击可发现；纯捷径，不藏独占奖励。 | deep-ruins |

## 数量汇总

| 节 | 条目数 |
| --- | ---: |
| 22. 远行装配与星图 | 11 |
| 23. 轨道站、升降塔与气态抽吸 | 18 |
| 24. 采掘工具与小型采矿机 | 13 |
| 25. 勘测图层整理 | 6 |
| **合计（本文件）** | **48** |

计数按矩阵展开，同一 id 全文只出现一次；正文里引用的已登记流体 id 不重复计数。
