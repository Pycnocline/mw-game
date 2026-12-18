# 物流类详细内容清单

**状态**　提案，待维护者确认。关联任务 #160。本文把 `docs/design/logistics/` 各篇出现过的设备、材料、组件、工具和外观件逐项列成清单，并补上设计里隐含但没写明的必需内容，如每档变体、各形态耗材、升级件、封存形态。机制与数值以各篇为准，本文不改规则。第二版按参考整合包的内容类别逐项查漏，并补上玩法循环（第 13 节）与有意不做（第 14 节）；标注“查漏新增，待补设计”的条目，设计篇尚无对应段落，数值也尚未给出，须维护者确认后先补设计篇再进入实现。

第三版（#205）逐个参考核对后新增的条目、玩法循环与有意不做，见同目录 `content-extra-storage.md`、`content-extra-transport.md`、`content-extra-control.md`、`content-loops-extra.md`、`content-coverage.md`。

## 与本目录各篇的对应

| 范围 | 对应篇 |
| --- | --- |
| 本文完整列出 | `tiered-chests.md`、`tiered-tanks.md`、`drawers.md`、`bulk-barrels.md`、`mass-storage.md`、`early-pipes.md`、`adjacent-transfer.md`、`machine-covers.md`、`pipes-by-material.md`、`transfer-nodes.md`、`bundled-conduits.md`、`routed-pipes.md`、`inventory-programs.md`、`frequency-storage.md`、`remote-interface.md` |
| 只留指针，见第 11 节 | `storage-network.md`、`autocrafting.md`、`fluid-network.md`、`recipe-to-pattern.md`、`remote-terminal.md`、`tunnel-manager.md`（由存储网络内容线程负责） |

## ID 约定

1. 全部写作 `base:小写下划线名`，全局唯一。已登记的标识原样沿用：`base:chest`、`base:tank`、`base:warehouse`、`base:pipe`、`base:pipe_t0` 至 `base:pipe_t7`、`base:fluid_pipe`、`base:fluid_pipe_t0` 至 `base:fluid_pipe_t7`，表中以「已登记」标出。`base:pipe`、`base:fluid_pipe` 是 `_t0` 的旧别名，不另计条目。
2. 档位后缀 `_t0` 至 `_t9` 在**同一族内**按升级顺序从 0 编号，表中的「档位」列同时写出对应的中文级别。管道、线槽能量条、单品库、单液库的 `_tN` 对应材料加工档或能级 N（八档，`_t8`、`_t9` 预留）。箱、罐、面件等小族只用到前几档。
3. 表中 `{0..7}` 表示展开成 `_t0` 至 `_t7` 共 8 个 id，`{a,b}` 表示列举展开，每个展开项算一条。
4. 品种锁、过滤、频码、线号、优先级、触发间隔、程序图都是设备的设置，不是物品，不单独列 id。
5. **封存形态不另设 id。** 拆下后封存内容的容器沿用原 id，内容作为该物品的数据携带，因此没有「封存桶」「封存罐」之类的重复条目。
6. 本类没有需要持续补给的耗材。动力由电力或发条提供，发条圈数是设备状态，不是物品。

## 1. 箱与桶与抽屉（就地容器）

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:chest` | 木箱（已登记） | t0 一级 | 24 格，起步容器 | tiered-chests |
| `base:chest_t{1..3}` | 铜箍箱、铁皮箱、钢柜 | t1 至 t3 二至四级 | 36、54、72 格；钢柜允许用搬运钩整箱封存 | tiered-chests |
| `base:warehouse` | 仓库（已登记） | 单档，起步 | 工厂试场的成品入库点：订单产物的最终落点与出货端，工作台用 8 块木板加 1 个木箱合成，沿用现有标识；不并入散货桶系，容量与出货规则见第 12 节第 1 条 | 0003、0001 |
| `base:barrel` | 散货桶 | 单档 | 单品种 4,096 件，品种锁可关 | bulk-barrels |
| `base:barrel_expander` | 扩容环 | 单档 | 每个加 4,096 件，一桶最多 4 个 | bulk-barrels |
| `base:overflow_void_kit` | 溢出销毁件 | 单档 | 满后销毁，须对品种确认一次；桶、抽屉柜、单品库、单液库通用 | bulk-barrels、drawers、mass-storage |
| `base:drawer_{1,2,4}` | 单格柜、双格柜、四格柜 | 按格数 | 每格基础容量 2,048、1,024、512 | drawers |
| `base:drawer_depth_kit` | 加深件 | 单档 | 每个让每格加一倍基础容量，最多 3 个 | drawers |
| `base:drawer_hub` | 联柜器 | 单档 | 连接 12 格内最多 32 个柜子，只进已有品种的格 | drawers |
| `base:drawer_convert` | 换算抽屉 | 单档 | 2 格共用一个总数，只接受双向无损的形态对 | drawers |
| `base:mass_vault_t{0..7}` | 单品库 | t0 至 t7 一至八级 | 单种物品，一级 32,000 件，每级乘 4 | mass-storage |
| `base:mass_tank_t{0..7}` | 单液库 | t0 至 t7 一至八级 | 单种液体，一级 256,000 毫升，每级乘 4 | mass-storage |
| `base:freq_chest` | 同频箱 | 单档 | 18 格，按三位频码共享一份库存 | frequency-storage |
| `base:container_lock` | 容器锁 | 单档 | 装在箱、桶、抽屉柜、单品库或单液库上，只允许所有者及其授权的玩家存取，管道与面件按已授权设备身份通行；联机时防止误取 | 查漏新增，待补设计 |

## 2. 储罐

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tank` | 陶罐（已登记） | t0 一级 | 12,000 毫升，常温 | tiered-tanks |
| `base:tank_t{1..2}` | 铜罐、钢罐 | t1 至 t2 二至三级 | 36,000、96,000 毫升；耐温中温、高温 | tiered-tanks |
| `base:freq_tank` | 同频罐 | 单档 | 16,000 毫升，按频码共享 | frequency-storage |

## 3. 升级件

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:chest_upgrade_t{0..2}` | 箱子升级件 | t0 至 t2 | 就地升一级：木箱到铜箍箱、铜箍箱到铁皮箱、铁皮箱到钢柜 | tiered-chests |
| `base:tank_upgrade_t{0..1}` | 储罐升级件 | t0 至 t1 | 就地升一级：陶罐到铜罐、铜罐到钢罐，液体保留 | tiered-tanks |
| `base:vault_upgrade_t{0..6}` | 单品库升级件 | t0 至 t6 | 整机原位升一级，内容保留 | mass-storage |
| `base:mass_tank_upgrade_t{0..6}` | 单液库升级件 | t0 至 t6 | 整机原位升一级，液体保留 | mass-storage |

## 4. 管道与线槽

### 4.1 物品管与流体管

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:pipe_t{0..7}` | 普通物品管（已登记） | t0 至 t7 | 每段一包最多 4 件，经一段 1,000、500 或 250 毫秒按加工档；拆下时本段货散落 | early-pipes、pipes-by-material |
| `base:pipe_sealed_t{0..7}` | 密封物品管 | t0 至 t7 | 同上吞吐，拆下时货随件封存并保存进度 | early-pipes、routed-pipes |
| `base:pipe_wide_t{0..7}` | 粗物品管 | t0 至 t7 | 用料 3 倍，每段一包最多 8 件；拆下时散落 | pipes-by-material |
| `base:pipe_wide_sealed_t{0..7}` | 密封粗物品管 | t0 至 t7 | 粗管的封存版 | pipes-by-material |
| `base:fluid_pipe_t{0..7}` | 流体管（已登记） | t0 至 t7 | 每秒通过 1,000 × (加工档 + 1) 毫升，按材料定耐温 | pipes-by-material |
| `base:fluid_pipe_wide_t{0..7}` | 粗流体管 | t0 至 t7 | 用料 3 倍，通过量 4 倍 | pipes-by-material |
| `base:fluid_pipe_quad_t{0..7}` | 四路流体管 | t0 至 t7 | 一格 4 条互相隔离的通道，每条为标准管的一半 | pipes-by-material |
| `base:pipe_plug` | 封堵件 | 单档 | 装在管道某一面，断开该面连接 | early-pipes |
| `base:pipe_filter` | 筛管 | 单档 | 白名单最多 9 项，只放行名单内物品 | transfer-nodes |
| `base:pipe_limiter` | 限量管 | 单档 | 其后容器每种物品最多保有设定数量 | transfer-nodes |
| `base:pipe_fork` | 分叉管 | 单档 | 按出口面编号轮流分配，跳过已满出口 | early-pipes |
| `base:pipe_sorter` | 分拣管 | 单档 | 每个出口面一份白名单，最多 6 项 | early-pipes |
| `base:pipe_extractor` | 抽取管 | 单档 | 接在容器上，每次动力脉冲抽一包最多 4 件 | early-pipes |
| `base:pipe_check` | 单向管 | 单档 | 货物只能沿箭头方向通过，防止岔路回流；封存与散落规则同普通管 | 查漏新增，待补设计 |
| `base:pipe_pickup` | 拾取管 | 单档 | 管口朝向地面，只吸入周围掉落的物品并送入管线，不向外喷出任何货物（通则 3） | 查漏新增，待补设计 |
| `base:fluid_pipe_extractor` | 流体抽取管 | 单档 | 接在储罐上，用与抽取管相同的三种动力抽液，补上无电阶段流体上线的入口 | 查漏新增，待补设计 |
| `base:fluid_pipe_filter` | 流体筛管 | 单档 | 只放行白名单液体，供一条干线给多个罐分液 | 查漏新增，待补设计 |
| `base:fluid_valve` | 流体单向阀 | 单档 | 液体只能沿箭头方向通过，防止回流与串罐 | 查漏新增，待补设计 |

### 4.2 复合线槽

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:conduit` | 复合线槽壳 | 单档 | 一格最多容纳 4 条（物品、流体、能量、信号各一条），默认各面为送入、线号 1 | bundled-conduits |
| `base:conduit_item` | 物品条 | 单档 | 每段 250 毫秒、一包最多 4 件，抽取面每 500 毫秒取一包 | bundled-conduits |
| `base:conduit_fluid` | 流体条 | 单档 | 每段 1,000 毫升，同线号同时只走一种液体，耐温中温 | bundled-conduits |
| `base:conduit_energy_t{0..7}` | 能量条 | t0 至 t7 | 等级与吞吐对应同档线缆的供电等级 | bundled-conduits |
| `base:conduit_signal` | 信号条 | 单档 | 传 0 至 15 的强度，不做运算 | bundled-conduits |
| `base:conduit_speed_kit` | 加速件 | 单档 | 抽取间隔减半，最多 2 个，即 125 毫秒 | bundled-conduits |

### 4.3 电缆（已登记，仅列出交界）

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:cable_t{0..7}` | 电缆（已登记） | t0 至 t7 | 属于电力类别，本类只引用；能量条的等级与它对应 | bundled-conduits |

## 5. 搬运节点、面件与接驳

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:hand_crank` | 手摇柄 | 起步 | 玩家右键一次让抽取管抽一包 | early-pipes |
| `base:clockwork_box` | 发条盒 | 一级 | 上满 20 圈，每秒释放一圈抽一包 | early-pipes |
| `base:small_driver` | 小型动力机 | 二级 | 接入能源，每秒抽一包，耗 2 单位 | early-pipes |
| `base:transfer_node` | 抽送节点 | 单档 | 贴在来源容器上，每 1,000 毫秒抽一包，维护有序目的地列表 | transfer-nodes |
| `base:transfer_boost_kit` | 提速件 | 单档 | 每个缩短 250 毫秒，最多 3 个 | transfer-nodes |
| `base:link_tab_item` | 物品接驳片 | 单档 | 贴在容器面上，同一接驳格最多 6 片，每 500 毫秒搬最多 4 件 | adjacent-transfer |
| `base:link_tab_fluid` | 流体接驳片 | 单档 | 每 500 毫秒搬最多 500 毫升 | adjacent-transfer |
| `base:cover_push_t{0..3}` | 推送件 | t0 至 t3 一至四级 | 推出或拉入相邻容器，每级速率加倍，一级 4 件每秒 | machine-covers |
| `base:cover_pump_t{0..3}` | 液泵件 | t0 至 t3 一至四级 | 推出或拉入相邻储罐，一级 1,000 毫升每秒 | machine-covers |
| `base:cover_meter` | 定量件 | 单档 | 补到、每次正好、保留三种模式，每次最多 16 件 | machine-covers |
| `base:cover_signal` | 信号件 | 单档 | 输出设备库存、进度或状态，强度 0 至 15 | machine-covers |
| `base:cover_valve` | 阀门件 | 单档 | 把设备一个面限定为只进、只出或封闭，管道才不会把产物吸回或把原料塞进出料面 | 查漏新增，待补设计 |
| `base:filter_card` | 过滤卡 | 单档 | 9 项白名单或黑名单，可插入接驳片、面件与线槽的物品面、流体面（线槽过滤件的处理结论，见第 12 节第 4 条） | adjacent-transfer、machine-covers |

## 6. 调度管网与库存程序

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:route_node` | 调度节点 | 单档 | 装在管段上面向一个容器，最多插 2 个模块 | routed-pipes |
| `base:route_mod_receive` | 收货模块 | 单档 | 接受指定或任意物品，带优先级 | routed-pipes |
| `base:route_mod_supply` | 供货模块 | 单档 | 把容器内物品提供给请求，可设白名单和保留量 | routed-pipes |
| `base:route_mod_maintain` | 维持模块 | 单档 | 让容器保持目标数量，扣除在途量后才补请求 | routed-pipes |
| `base:route_mod_desk` | 请求台模块 | 单档 | 玩家选物品和数量，向网络下单 | routed-pipes |
| `base:dispatch_console` | 调度台 | 单档 | 画流程图程序，每秒最多搬 128 件或 16,000 毫升 | inventory-programs |
| `base:dispatch_tap` | 挂线接头 | 单档 | 装在容器或机器上并命名、编组，供调度台指挥 | inventory-programs |
| `base:dispatch_line` | 挂线 | 单档 | 只传指令，总长不超过 64 格，一台调度台最多 16 个接头 | inventory-programs |
| `base:dispatch_disk` | 程序盘 | 单档 | 存放一份程序图，可在调度台之间复制、备份与分享，一盘一份 | 查漏新增，待补设计 |

## 7. 同频与远程

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:zone_relay` | 跨区中继 | 单档 | 同频与遥接口跨区使用，需两个区域各放一个，属 I4 | frequency-storage、remote-interface |
| `base:remote_port` | 遥接口 | 单档 | 绑定一个目标容器或储罐，每窗口最多 32 件或 4,000 毫升 | remote-interface |
| `base:locator_chip` | 定位芯片 | 单档 | 写入目标实体、区域、坐标与接入面，只定位不授权 | remote-interface |
| `base:freq_pouch` | 同频随身袋 | 单档 | 随身携带的同频端点，设三位频码后可打开对应频码的同频箱库存，靠自带电量运行，不改变库存规则 | 查漏新增，待补设计 |

## 8. 工具

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tool_wrench` | 物流扳手 | 单档 | 设置面件方向、旋转、拆装管件，拆下载货管件时按规则散落或封存 | early-pipes、machine-covers |
| `base:tool_probe` | 物流探针 | 单档 | 查看管线、线槽、调度节点的目的地列表、限速和等待原因 | transfer-nodes、routed-pipes |
| `base:tool_carry_hook` | 搬运钩 | 单档 | 把钢柜或散货桶连同内容封存成随身物品，持有时不能疾跑、只能拿一个 | bulk-barrels、tiered-chests |
| `base:tool_locator` | 定位器 | 单档 | 记录目标容器信息并写入定位芯片 | remote-interface |
| `base:tool_config_copy` | 配置拷贝器 | 单档 | 复制并粘贴面件、接驳片、线槽面的设置，减少逐个检查（设计隐含需求，待确认） | machine-covers、bundled-conduits |

## 9. 材料与组件（物流专用）

通用板材、齿轮、线等形态由材料提案（#24）声明，本类只列物流专用组件。

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:part_chest_frame_t{0..3}` | 箱体框架 | t0 至 t3 | 各级箱子的主件，由对应金属板与木料合成 | tiered-chests |
| `base:part_tank_liner_t{0..2}` | 罐体衬层 | t0 至 t2 | 各级储罐的主件，决定耐温档 | tiered-tanks |
| `base:part_barrel_stave` | 桶板 | 单档 | 散货桶主件，木板与铁件合成 | bulk-barrels |
| `base:part_drawer_slide` | 抽屉滑轨 | 单档 | 抽屉柜、换算抽屉的主件 | drawers |
| `base:part_convert_core` | 换算芯 | 单档 | 换算抽屉的核心，保存比例与总数 | drawers |
| `base:part_spring` | 发条弹簧 | 单档 | 发条盒的储能件 | early-pipes |
| `base:part_extract_head` | 抽取头 | 单档 | 抽取管、抽送节点的取货机构 | early-pipes、transfer-nodes |
| `base:part_valve` | 分流阀芯 | 单档 | 分叉管、分拣管的出口选择件 | early-pipes |
| `base:part_mesh` | 滤网片 | 单档 | 筛管、过滤卡、限量管的筛选件 | transfer-nodes |
| `base:part_seal_ring` | 密封圈 | 单档 | 密封管、四路流体管、线槽的密封件 | pipes-by-material、bundled-conduits |
| `base:part_cover_core_t{0..3}` | 面件核心 | t0 至 t3 | 推送件与定量件的驱动核心，随级别增强 | machine-covers |
| `base:part_pump_core_t{0..3}` | 泵核心 | t0 至 t3 | 液泵件的驱动核心 | machine-covers |
| `base:part_link_tab` | 接驳片基件 | 单档 | 两种接驳片的共用基件 | adjacent-transfer |
| `base:part_route_chip` | 调度芯片 | 单档 | 调度节点与各模块的存储与路由芯片 | routed-pipes |
| `base:part_program_chip` | 程序芯片 | 单档 | 调度台的流程执行芯片 | inventory-programs |
| `base:part_freq_crystal` | 频率晶片 | 单档 | 同频箱与同频罐用于区分频码的晶片 | frequency-storage |
| `base:part_relay_antenna` | 中继天线 | 单档 | 跨区中继的核心件 | frequency-storage |
| `base:part_big_cell_core` | 海量存储核 | 单档 | 单品库与单液库的核心，随能级叠加 | mass-storage |
| `base:part_pickup_mouth` | 拾取口 | 单档 | 拾取管的吸入口件 | 查漏新增，待补设计 |
| `base:part_lock_cylinder` | 锁芯 | 单档 | 容器锁的核心件，记录所有者与授权名单 | 查漏新增，待补设计 |
| `base:part_disk_blank` | 空白盘片 | 单档 | 程序盘的基件 | 查漏新增，待补设计 |

## 10. 装饰与功能方块

| id | 名称 | 档位 | 作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:label_plate` | 名牌 | 单档 | 贴在桶、抽屉、库的正面，显示自定义名称 | bulk-barrels、drawers |
| `base:gauge_window` | 液位窗 | 单档 | 嵌在储罐或单液库上，直接显示液位 | tiered-tanks |
| `base:pipe_bracket` | 管道支架 | 单档 | 固定管线的纯装饰件，不传输 | early-pipes |
| `base:conduit_cover` | 线槽护板 | 单档 | 遮住整束线槽的外观件，不改变连接 | bundled-conduits |
| `base:facade_plate` | 伪装板 | 单档 | 让管线、线槽或面件外观变成相邻方块的样子，不改变连接与传输 | 查漏新增，待补设计 |
| `base:cosmetic_frame` | 外饰框 | 单档 | 为箱、桶、抽屉柜换外观材质，不改变容量与规则 | 查漏新增，待补设计 |
| `base:pipe_color_band` | 色环 | 单档 | 套在管线或线槽上做颜色标记，便于在密集管线中分辨线路，不影响连接 | 查漏新增，待补设计 |
| `base:status_lamp` | 状态灯 | 单档 | 读入信号强度并按强度变色发光，用来一眼看出堵塞、缺料、满仓 | 查漏新增，待补设计 |
| `base:pipe_sight` | 观察段 | 单档 | 一段透明管，从外面能看到管内货物，传输规则同同档普通管 | 查漏新增，待补设计 |

## 11. 由存储网络内容线程负责

下列篇目的完整内容清单（线缆与总线、控制器、终端、驱动器与存储盘、接口、供料口、处理器、工艺卡、隧道端点、随身终端、接入点等）由「实现数字存储网络全套内容」线程编写，本文不重复：`storage-network.md`、`autocrafting.md`、`fluid-network.md`、`recipe-to-pattern.md`、`remote-terminal.md`、`tunnel-manager.md`。与本文的交界如下。

| 交界 | 本文提供 | 存储网络线程提供 |
| --- | --- | --- |
| 外部存储接口 | 被接入的真实容器：箱、桶、抽屉柜、单品库、单液库、同频箱和同频罐 | 外部存储接口、隔离口的 id 与规则 |
| 封存的单品库 | 封存件的数据格式（第 1 节） | 驱动器识别封存件并当作只读单品盘 |
| 供料口与面件 | 推送件、定量件、液泵件（第 5 节） | 供料口；同一设备面二者不能共存 |
| 线缆与材料 | 能量条对应的 `base:cable_t{0..7}`（电力类别） | 存储网络专用线缆所需的导电线、绝缘皮、屏蔽箔等材料 |
| 跨区中继 | `base:zone_relay`（第 7 节） | 隧道、接入点不得重复定义中继 |
| 隧道与线槽 | 复合线槽（第 4.2 节） | 通道、物品、流体、能量隧道端点，两者各自独立 |
| 调度台读取网络库存 | 调度台只通过信号接收网络库存检测器的信号 | 网络库存检测器 |
| 诊断工具 | 物流探针只覆盖本类设备 | 网络诊断工具 |

## 数量汇总

按展开后的 id 数量统计，第 4 节不含引用电力类别的 `base:cable_t{0..7}` 共 8 条，仓库只计 1 条已登记 id。第二版新增 17 条。

| 节 | 内容 | 条目数 | 其中第二版新增 |
| --- | --- | ---: | ---: |
| 1 | 箱、桶、抽屉与海量存储 | 32 | 1 |
| 2 | 储罐 | 4 | 0 |
| 3 | 升级件 | 19 | 0 |
| 4 | 管道与线槽（4.1 共 67，4.2 共 13） | 80 | 5 |
| 5 | 搬运节点、面件与接驳 | 19 | 1 |
| 6 | 调度管网与库存程序 | 9 | 1 |
| 7 | 同频与远程 | 4 | 1 |
| 8 | 工具 | 5 | 0 |
| 9 | 物流专用材料与组件 | 32 | 3 |
| 10 | 装饰与功能方块 | 9 | 5 |
| 合计 | | 213 | 17 |

其中已登记的 id 共 19 个：`base:chest`、`base:tank`、`base:warehouse`、`base:pipe_t{0..7}`、`base:fluid_pipe_t{0..7}`，其余为本文新增。第 13 节另列 31 条玩法循环，第 14 节列 20 条有意不做的参考内容。

## 12. 待补与交界备注

### 12.1 上一版待确认的处理结论

1. **`base:warehouse`。** 它不是散货容器，而是工厂试场里订单成品的最终落点（出货端、产物入库点，对应 0001、0003 里的公共仓库）：装配机和压机的出货管线通到它，满了时现有的停机原因是“仓库已满”，没有连上时是“仓库未连接”。建议定位为**订单入库口**：单档，起步可得，内部 72 格，与钢柜同格数，满时沿用现有停机原因，参与输出预留；不并入散货桶系，不另设升级路径。进入 I3 后订单产物改入存储网络，入库口退为“没有网络时的落点”，仍保留。**请维护者确认格数与是否保留到后期。**
2. **线槽过滤件。** 结论：**需要，但不新增物品**。线槽的物品条、流体条在同线号内去向不可限，没有过滤会逼玩家为每种物料各占一个线号（只有 8 个）。处理方式是让现有 `base:filter_card` 也能插入线槽的物品面与流体面，规则（9 项、白名单或黑名单）完全相同，已写进第 5 节该条的作用栏。`bundled-conduits.md` 需补一句“面可插过滤卡”。
3. **配置拷贝器 `base:tool_config_copy`。** 保留。理由：面件、接驳片、线槽面的设置项多，造多台同款机器时逐个设置是主要的重复劳动；它不引入新规则，只复制已有设置。第 13 节的“复制产线”循环依赖它。
4. 线槽过滤件的 `base:conduit_filter` 不再保留为待办。

### 12.2 仍待维护者确认

1. 物品形态（板、齿轮、线、铜片等）和材料的加工档、耐温档由材料提案（#24）声明，本类组件配方依赖这些形态，待材料提案确定后补全配方。
2. 密封物品管的服务时间在 `early-pipes.md` 的 #22 口径下与普通管不同，而 `pipes-by-material.md` 按加工档统一取值，二者的关系待确认。
3. 第 9 节组件的配方树、产线和每档材料要求，需在对应设备出现的成长阶段（I1 至 I4）补进配方数据，不在本文展开。
4. 抽送节点、调度节点、遥接口目前只有提速件与加速件，如需更多升级档位须先改设计篇。
5. 能量条的各档能级与电缆保持一一对应，若电力类别调整档数，第 4.2 节随之调整。
6. **第二版新增的 17 条需要先补设计篇再实现**：容器锁（权限规则写进各容器篇与通则）、单向管与流体单向阀（`early-pipes.md`、`pipes-by-material.md`）、拾取管（掉落物实体的拾取范围与速率，`early-pipes.md`）、流体抽取管（抽液速率，`early-pipes.md`）、流体筛管（`pipes-by-material.md`）、阀门件（`machine-covers.md`）、程序盘（`inventory-programs.md`）、同频随身袋（`frequency-storage.md`，要定自带电量与计费口径）、伪装板、外饰框、色环、状态灯、观察段（外观与读信号规则，可合并成一篇装饰与指示小文）。
7. 同频随身袋与 `remote-terminal.md` 的随身终端在功能上有交叠（都是随身访问库存）。建议保留随身袋，只访问同频库存，不访问存储网络，由维持随身终端的线程确认边界。

## 13. 玩法循环

每条一行：循环名｜起点｜步骤涉及的 id｜产出与反馈｜解锁档位。id 沿用本文的展开写法。第 1 至 6 条是容器与存储路径，第 7 至 12 条是早期搬运阶梯，第 13 至 23 条是专项搭建循环，第 24 条是从手工到规模供应的总阶梯，第 25 至 31 条是排障、改造、回收、安全与美化循环。每个 id 至少出现在一条循环里，纯装饰条目在循环 31 中以“纯装饰”标明。

| 序 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| ---: | --- | --- | --- | --- | --- |
| 1 | 手工存取与整理 | 背包塞满、地上散着矿石 | `base:chest`、`base:tank`、`base:label_plate` | 箱按物品分类，名牌标明内容，随手取用不再翻找 | I1 |
| 2 | 箱子升级路径 | 木箱 24 格不够用 | `base:chest`、`base:chest_t{1..3}`、`base:chest_upgrade_t{0..2}`、`base:part_chest_frame_t{0..3}` | 每炼出新金属就原地升一级，格位和物品不动，格数 24、36、54、72 逐级可见 | I1 至 I1 末 |
| 3 | 储罐升级与液位 | 陶罐装不下，或液体温度超限被拒 | `base:tank`、`base:tank_t{1..2}`、`base:tank_upgrade_t{0..1}`、`base:part_tank_liner_t{0..2}`、`base:gauge_window` | 罐子原地升级，液体保留，耐温档提高，液位窗直接读数 | I1 末至 I2 |
| 4 | 单品囤积 | 某种矿或煤占满箱子 | `base:barrel`、`base:barrel_expander`、`base:part_barrel_stave` | 一桶存同一种货，品种锁保证取空后不混放，扩容环逐个加量到上限 | I1 |
| 5 | 抽屉墙整理 | 种类多、桶占地太大 | `base:drawer_{1,2,4}`、`base:drawer_depth_kit`、`base:drawer_hub`、`base:part_drawer_slide`、`base:label_plate` | 一面墙几十种物品，联柜器一个口进出，缺格时提示先手放一件 | I1 末至 I2 |
| 6 | 形态换算囤货 | 粉、碎粉来回合成很烦 | `base:drawer_convert`、`base:part_convert_core` | 小单位直接攒成大单位，两格显示同一个总数，没有取整损耗 | I2，材料提案确定后 |
| 7 | 无电搬运阶梯 | 第一台机器造好，要把箱里的料送进去 | `base:hand_crank`、`base:clockwork_box`、`base:small_driver`、`base:pipe_extractor`、`base:pipe_t0`、`base:part_spring`、`base:part_extract_head` | 先右键手摇出一包，再上发条自动出货，最后接电：每一级都能看到货物在管里走 | 起步、I1、I1 末 |
| 8 | 管线分流与封堵 | 一条管要供几台机器，且只放对的东西 | `base:pipe_fork`、`base:pipe_sorter`、`base:pipe_plug`、`base:part_valve`、`base:pipe_check` | 货按出口顺序轮流去，分拣口各走各的，封堵件断开多余的面，单向管挡住回流 | I1 末 |
| 9 | 管线材料升级 | 管线吞吐跟不上机器 | `base:pipe_t{0..7}`、`base:pipe_wide_t{0..7}`、`base:fluid_pipe_t{0..7}`、`base:fluid_pipe_wide_t{0..7}`、`base:part_seal_ring` | 换更高档材料的管，每段服务时间缩短；需要大流量时换粗管，用料 3 倍 | I1 末至 I4 |
| 10 | 抽送节点定向分配 | 不想逐根接抽取管 | `base:transfer_node`、`base:transfer_boost_kit`、`base:pipe_filter`、`base:pipe_limiter`、`base:part_mesh` | 节点自己抽，货按目的地列表轮流投递，筛管挡无关货，限量管让每台机器只囤够用的量 | I1 末至 I2 |
| 11 | 液体上线 | 第一种液体要送出罐子 | `base:fluid_pipe_extractor`、`base:fluid_pipe_filter`、`base:fluid_valve`、`base:fluid_pipe_quad_t{0..7}`、`base:cover_pump_t{0..3}`、`base:part_pump_core_t{0..3}`、`base:link_tab_fluid` | 抽液入管，筛管给不同罐分液，单向阀防串罐，四路管一格走四种液体；有电后改用液泵件 | I1 末至 I3 |
| 12 | 容器间面对面搬运 | 两个箱子并排，只想让货从一个到另一个 | `base:link_tab_item`、`base:part_link_tab`、`base:filter_card` | 接驳格里的箭头线显示流向，可设过滤与目标数，不需要铺管 | I1 末 |
| 13 | 机器面件调谐 | 机器出料口被管吸空或塞满 | `base:cover_push_t{0..3}`、`base:part_cover_core_t{0..3}`、`base:cover_meter`、`base:cover_valve`、`base:cover_signal`、`base:tool_config_copy` | 面件上的箭头与图标示出配置，补到、每次正好、保留三种定量，一台调好后拷贝给同款机器 | I1 末至 I3 |
| 14 | 线槽整束布线 | 机房里五种管线挤成迷宫 | `base:conduit`、`base:conduit_item`、`base:conduit_fluid`、`base:conduit_signal`、`base:conduit_speed_kit`、`base:part_seal_ring` | 一格四条介质，线号隔离去向，加速件让抽取间隔减半，过滤卡限定每个面可通过的货 | I2 |
| 15 | 能量条接入 | 线槽要顺带给机器供电 | `base:conduit_energy_t{0..7}`、`base:cable_t{0..7}` | 能量条与同档电缆对应，等级不匹配时给出供电不足的原因 | I2 |
| 16 | 调度管网按需调货 | 厂里供货点、收货点多了，想“要多少给多少” | `base:route_node`、`base:route_mod_receive`、`base:route_mod_supply`、`base:route_mod_maintain`、`base:route_mod_desk`、`base:part_route_chip` | 请求台下单，网络找最近供货点发货，维持模块自动补到目标量，节点上看得到在途和预留 | I2 |
| 17 | 画程序做调度 | 想让多个容器按条件互相搬 | `base:dispatch_console`、`base:dispatch_tap`、`base:dispatch_line`、`base:part_program_chip`、`base:dispatch_disk`、`base:part_disk_blank` | 流程图逐节点显示上次执行结果；好用的程序存进盘里，复制到别的调度台或备份 | I2 |
| 18 | 同频共享与随身取用 | 两处基地要共用一批货，或外出需要补给 | `base:freq_chest`、`base:freq_tank`、`base:freq_pouch`、`base:part_freq_crystal` | 同一频码到处共享同一份库存，近 50 条记录可查；随身袋在外面也能取 | I2 |
| 19 | 跨区远程存取 | 另一个区域的箱子要取货 | `base:zone_relay`、`base:part_relay_antenna`、`base:remote_port`、`base:locator_chip`、`base:tool_locator` | 定位器记目标写入芯片，遥接口隔空存取，窗口限额和耗电在界面逐项显示 | I2，跨区属 I4 |
| 20 | 海量单品存储 | 主料、燃料堆成山 | `base:mass_vault_t{0..7}`、`base:mass_tank_t{0..7}`、`base:vault_upgrade_t{0..6}`、`base:mass_tank_upgrade_t{0..6}`、`base:part_big_cell_core` | 一级到八级逐级原位升级，内容保留；输出保护让副产物不会卡死工厂 | I3 至 I4 |
| 21 | 溢出治理 | 副产物占满桶，机器停机 | `base:overflow_void_kit` | 对品种确认后满即销毁，红框与累计损耗提醒玩家这里在浪费资源，可回头升级容器 | I1 至 I4 |
| 22 | 工厂入库 | 订单成品需要一个固定落点 | `base:warehouse` | 装配机与压机的产物走管线进入仓库，满了或没连上时给出具体停机原因 | 起步 |
| 23 | 抽取拾荒 | 刷怪或采集后地上掉了一堆东西 | `base:pipe_pickup`、`base:part_pickup_mouth`、`base:pipe_t0` | 拾取管吸入周围掉落物并沿管送进箱子，不会向外喷物 | I1 末 |
| 24 | 从手工到规模供应的阶梯 | 第一箱料需要搬到第一台机器 | 手摇（`base:hand_crank`）、发条（`base:clockwork_box`）、抽送（`base:transfer_node`）、线槽（`base:conduit`）、调度（`base:route_node`）、程序（`base:dispatch_console`）、同频与遥接口（`base:freq_chest`、`base:remote_port`）、海量库（`base:mass_vault_t0`），最后交棒给存储网络 | 每一级都解决上一级的瓶颈：手工、无电、有电、定向、按需、可编程、远程、海量，最终接入存储网络（由另一线程负责） | I1 至 I4 |
| 25 | 堵塞排查 | 设备停了，或货停在管里不动 | `base:tool_probe`、`base:pipe_sight`、`base:status_lamp`、`base:cover_signal`、`base:pipe_color_band` | 探针读出等待原因和缺口数量，观察段看到货停在哪一段，状态灯把满仓或缺料变成颜色，色环帮助顺线路 | I1 末至 I2 |
| 26 | 管线改造与换件 | 想把普通管换成密封管，或改线路 | `base:tool_wrench`、`base:pipe_sealed_t{0..7}`、`base:pipe_wide_sealed_t{0..7}` | 空管直接拆装，载货的密封管拆下后货随件封存，原样放回续运，不丢货 | I1 末 |
| 27 | 整箱搬迁 | 基地要换位置，钢柜和桶里装满了东西 | `base:tool_carry_hook` | 搬运钩把钢柜或桶连同内容封存成随身物品，持有时不能疾跑，放下后原样恢复 | I1 末 |
| 28 | 拆除回收 | 废弃的产线要拆 | `base:tool_wrench`、`base:tool_carry_hook`、`base:pipe_plug` | 先封堵再拆，空件回收为原材料，载货件按规则散落或封存，货物总数始终守恒 | I1 末 |
| 29 | 复制产线 | 同款机器要再造五台 | `base:tool_config_copy`、`base:filter_card`、`base:cover_push_t{0..3}` | 一次配好后复制粘贴，省去每个面件、接驳片、线槽面的重复设置 | I2 |
| 30 | 容器上锁 | 联机时共用基地，不想被误取 | `base:container_lock`、`base:part_lock_cylinder` | 只有所有者和被授权者能存取，管道与面件以授权的设备身份通行，其他人看到明确提示 | I2 |
| 31 | 美化与整理 | 基地跑通后想整齐好看 | `base:pipe_bracket`、`base:conduit_cover`、`base:facade_plate`、`base:cosmetic_frame`（以上均纯装饰，不影响传输） | 管线固定、遮盖、伪装成墙面，容器换外观；装饰件不改变规则，也不参与能耗 | 任意 |

## 14. 有意不做

以下参考内容经过比对，判断不适合 mw-game 或已被自有机制覆盖，不新增条目。理由用本项目的口径写。

| 序 | 不做的内容 | 理由 |
| ---: | --- | --- |
| 1 | 五级以上的更高档箱子，以及透视型大箱 | 箱格数止于 72，更大的量交给散货桶、抽屉柜、海量库和存储网络，避免箱子取代更好的存储方式（`tiered-chests.md`） |
| 2 | 用于恶搞的超大箱、创造模式无限容量件 | 沙盒调试靠调试命令，不进入合成树 |
| 3 | 三种形态的压缩抽屉（如粒、锭、块三格） | 换算抽屉只收双向无损的形态对，两格足够；三级换算会引入取整损耗 |
| 4 | 桶与抽屉自带的自动输出升级、红石升级 | 自动输出由推送件和接驳片完成，库存信号由信号件完成，避免两套规则并存 |
| 5 | 随机分叉、随机分发的管道 | 违背确定顺序（通则 4），自动化无法复核 |
| 6 | 销毁型管道、会喷出货物的管口 | 不暗中销毁（通则 3）；销毁只能通过溢出销毁件对品种确认 |
| 7 | 管道逻辑门与线路（管上放触发器） | 控制逻辑交给调度台程序与信号条，逻辑类别另有分工 |
| 8 | 管道颜色滤镜、按颜色分流 | 用线槽的线号和分拣管的白名单即可，不另设颜色机制；色环只是外观 |
| 9 | 管道内的燃烧动力机，以及会过热爆炸的动力机 | 动力来自手摇、发条或电力，没有过热惩罚（`early-pipes.md` 已说明） |
| 10 | 调度节点的“制作”模块 | 自动制作由制作处理器与工艺卡负责，不在本类重复 |
| 11 | 调度管网的流体货物、流体请求链 | 流体走流体管、线槽流体条、泵和储罐；调度网只送物品，规则更简单 |
| 12 | 调度管网的卫星站、中转站、防火墙 | 每节点最多 2 个模块已覆盖主要场景；权限归容器和请求台的权限检查 |
| 13 | 头显、护目镜类的网络显示 | 物流探针、状态灯和观察段已满足诊断需要，不引入装备依赖 |
| 14 | 调度节点按物品自动分拣的专用模块 | 收货模块的物品名单与分拣管已能做到 |
| 15 | 遥接口的能量、信号、存储网络通道芯片 | 能量由电力类别负责，信号由信号条负责，网络由存储网络负责，遥接口只代理物品与流体 |
| 16 | 遥接口的伪装升级、水库、天窗、阻断交互等无关扩展 | 与物流无关，由方块与建筑类别另行处理 |
| 17 | 接驳片自带的内置合成台 | 工作台已存在，不在接驳件上叠功能 |
| 18 | 同频容器的扩容件与升级档 | 同频库存容量固定（箱 18 格，罐 16,000 毫升），入口增减不改容量（`frequency-storage.md`） |
| 19 | 调度台的外部脚本、外设接口与可编程计算机 | 逻辑与可编程控制是另一个类别 |
| 20 | 背包类随身存储 | 属装备类，不在物流类重复；随身取用只由同频随身袋与随身终端承担 |

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
