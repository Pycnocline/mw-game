# 世界与采掘类 · 玩法循环（补充）

**状态**　提案，待维护者确认。关联任务 #205。本文是 [`content-loops.md`](content-loops.md) 的续篇，把 [`content-added-a.md`](content-added-a.md) 与 [`content-added-b.md`](content-added-b.md) 新增的条目串成循环，编号接 L43。写法、id 省略 `base:` 前缀与档位含义与前一份相同。每个新增 id 至少出现在一条循环里。

## 七、远行装配、流体与采矿补充

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L44 | 远行舱装配与出发前检查 | 勘测进度达标，四类组件已备齐 | `capsule_workbench` → `region_map_panel` → `capsule_fuel_loader` → `capsule_cargo_{loader,unloader}` → `landing_flag` | 装配台列出缺哪件；星图面板选定目的区域并显示往返燃料；加注、装货后出发；首次落地自动立旗并点亮图层 | 2 |
| L45 | 外域地面车辆 | 近外域需要跑图 | `rover_part_{chassis,wheel,cargo_box}` → `rover_refuel_pad` → `item_fluid_canister` | 三类部件合成探索车；补给垫停放即补；没有补给时车辆照常停放，不被困 | 2 |
| L46 | 喷口取流体 | 外域地表看到喷口 | `surface_vent_{near,far,deep}` → `vent_cap` → `item_fluid_canister` | 罩住喷口得到稳定、不衰减的少量流体，手提回基地启动第一批外域化工 | 1 |
| L47 | 隧道自动采矿 | 挖隧道发现零散矿点集中 | `tool_probe_rod` → `miner_tunnel_mount` → `miner_tunnel_t{1,2,3}` | 先用探岩杆避让水与空洞，再架设小型采矿机沿直线掘进，只采矿体与零散矿点，产出送回输出口 | 1 |
| L48 | 造景取石 | 想把岩体完整搬回基地 | `tool_rock_saw_t{1,2,3}` → `crag_rock`、`hardpan` → `landmark_{boulder,spire,arch}` | 切锯采下整块岩体，用于展示；地标岩只作远眺参照，不可开采 | 1 |
| L49 | 采集植物特产的省力法 | 植物特产需求变大 | `tool_sickle_t{0,1,2}` → `flora_{cattail,kelp,leaf_pile}` → `specialty_{resin_vine,frost_moss}` | 一次割取 3 × 3 范围内的植物特产与芦苇；晶簇类不受影响 | 0 |
| L50 | 地貌带寻访 | 保底检查失败，或想找某类特产 | `biome_guide` → `biome_compass` → `biome_surface_*` → `mud` → `stalagmite` → `cave_crystal` | 图鉴显示已发现与未发现的地貌带，罗盘指向最近一处；湿地泥浆只减速不致伤，溶洞里的石笋与洞晶提供路标与微光 | 0 |

## 八、勘测与遗迹补充

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L51 | 图层整理 | 勘测图层上标记变多 | `survey_filter_panel` → `survey_waypoint` → `survey_depleted_mark` → `survey_layer_reset` | 按矿种高亮，放路标，采空的矿床自动淡化；清除图层需二次确认，不影响队伍已合并的部分 | 0 |
| L52 | 遗迹层图与暗门 | 进入遗迹第 2 层以下 | `ruin_map_item` → `tool_probe_rod` → `ruin_hidden_door` | 层图显示格局与封门位置；用探岩杆点击可发现暗门，纯捷径，不藏独占奖励 | 0 |

## 九、营地、轨道与大型设施补充

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L53 | 露天营地屏蔽 | 外域辐照区需要露天作业 | `hab_shield_field_t{3,4}` → `hab_shield_field_pylon` | 在半径 8 或 16 格的范围内抵消辐照 1 至 2 级，不必整体封舱；断电即停并提示 | 3 |
| L54 | 轨道站管理 | 站已能航行，要规划扩建与权限 | `station_mass_scale` → `station_config_terminal` | 动工前称重估算推力；终端命名、选图标，并与停靠权限共用名单 | 5 |
| L55 | 气态天体抽吸 | 站航行到气态轨道位 | `station_siphon_casing` → `station_siphon_t{1,2}` → `station_siphon_pipe` → `siphon_depth_panel` | 设定深度 1 至 4，界面列出每个深度对应的流体与每周期产量；缺管段时提示缺几段 | 6 |
| L56 | 升降塔扩建 | 升降塔主体已建成，想增加模块 | `lift_casing_{base,support,inner}` → `lift_cable` → `lift_motor_t{1,2,3}` → `lift_filter_panel` → `lift_booster_port` → `lift_drone_dock` | 电机等级决定槽位与模块等级上限；筛选板排除不要的矿团类型；增益口投入介质提高带回量；无人机仓显示在途与缺额 | 7 |
| L57 | 萃取塔筛选 | 萃取塔产出里混有不需要的矿种 | `extractor_filter_panel` → `extractor_status_panel` | 白名单或黑名单只产指定矿种，被排除的矿种不占序列位置 | 6 |
| L58 | 浮礁核心检查 | 抵达一座新浮礁 | `reef_core_{crystal,slag,tundra}` → `reef_core_gauge` → `energy_cluster_gauge` | 核心决定该礁主题、特产与能量簇位置；读数仪一次列出半径、特产、容量与恢复速率 | 4 |
| L59 | 门网配置 | 要把门接入自动化或与他人互通 | `gate_core_crystal` → `gate_dial_crystal` → `gate_address_card` → `gate_signal_port` → `gate_base_camo` | 缺晶体时框架只显示轮廓；拨号晶体决定可存地址数；地址卡可复制给他人；信号口只输出状态，不能拨号 | 5 |
| L60 | 秘境陈列 | 解封后想展示成果 | `realm_pedestal` → `realm_progress_stele` | 陈列台显示来源区与数量；进度碑随解封逐面点亮 | 3 |

## 十、试验地块环境与里程碑

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出/反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | :-: |
| L61 | 地块环境定制 | 想复现某个区域的测试条件 | `plot_layer_editor` → `plot_sky_panel` → `plot_weather_panel` → `plot_void_switch` → `plot_center_marker` → `plot_preset_table` → `plot_door_relink` | 自定义地层与天空、切天气、切空域；预设可随蓝图导出；地块门被拆后可重新连回，不丢内容 | 1 |
| L62 | 里程碑 | 第一次完成某项世界类成就 | `trophy_world_{first_drill,first_rig,first_pump,first_capsule,first_station,first_gate,first_reef,realm_first,realm_all,ruin_deep,first_extractor,first_lift}` | 首次达成时发放奖杯，底座显示时间；不重复、不收回，不提供属性加成 | 1 |

## 循环链补充

- **起点线补充**：L50 → L49 → L47 → L52，找地貌带、割特产、隧道采矿、探遗迹暗门。
- **远行线补充**：L44 → L45 → L46 → L53，装配、跑图、取喷口流体、建屏蔽营地。
- **规模线补充**：L54 → L55 → L56 → L57 → L59，轨道站管理、气态抽吸、升降塔扩建、萃取塔筛选与门网配置。
- **独立支线**：浮礁核心检查（L58）、秘境陈列（L60）、地块环境定制（L61）与里程碑（L62）不阻塞主线。
- 勘测图层整理（L51）与造景取石（L48）随时可做，不改变进度。
