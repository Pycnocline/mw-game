# 工具与辅助 · 内容清单 · 功能方块、小物件与查询导航

**状态**　提案，待维护者确认。关联 Issue #165。

本文件列出便利方块、小物件、地图与导航物品、领地相关条目、背包整理与查询类界面功能。对应篇目：`utility-blocks`、`misc-gadgets`、`map-waypoints`、`claims-and-homes`、`look-at-info`、`find-item`、`recipe-lookup`、`process-diagrams`、`inventory-sorting`，以及 `night-darkness` 中的亮度规则。

**ID 约定**　`base:` 加小写下划线。界面功能没有物品形态，用 `base:ui_` 前缀登记功能标识，只用于功能开关、解锁与指南页关联，计入数据条目。已有标识原样沿用。

**档位含义**　`t0` 为手工即可，`t1` 起需要对应产线。界面功能的“档位”写首次可用的阶段（G 或 I）。

## 便利方块与小物件（10 条）

不提供自动破坏器与放置器，这类功能交给工业设备。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:lift_pad` | 升降台 | t1 | 同一纵列、相隔不超过 32 格的两块之间，跳跃上行、潜行下行，瞬间到达 | `utility-blocks` |
| `base:relic_chest` | 遗物箱 | — | 死亡时在死亡位置生成，存入背包物品；只有死者或队伍成员能开，不被爆炸破坏；一开始就生效，不用制作 | `utility-blocks` |
| `base:glider` | 滑翔翼 | t1 | 手持展开，下落每秒 2 格，水平每秒 8 格 | `utility-blocks` |
| `base:wrench` | 扳手 | t1 | 右键旋转，潜行右键预览拆卸并重新检查目标身份、版本与权限；拆下的设备保留六面设置 | `misc-gadgets` |
| `base:drop_collector` | 掉落收集器 | t1 | 把 5×5×3 范围内的掉落物吸入内置 9 格仓库，可被物流抽取，不耗电 | `misc-gadgets` |
| `base:campfire` | 营火 | t0 | 野外营地点光源，亮度 12，木柴烧 8 分钟，半径 8 格内敌对生物不生成；与睡袋、远行背囊组成营地，不改变重生点，也不做烹饪（补充） | `night-darkness`、`field-bedroll` |
| `base:sponge` | 海绵 | t0 | 放下后吸走半径 4 格内的水源块，吸满变湿海绵，在熔炉里烘干复用；施工排水用（补充） | `utility-blocks` |
| `base:bounce_pad` | 弹跳垫 | t1 | 落上去不受坠落伤害并弹起 6 格，潜行穿过；不改变水平速度（补充） | `utility-blocks` |
| `base:chest` | 箱子（已有） | t0 | 通用容器 | `inventory-sorting` |
| `base:warehouse` | 仓库（已有） | t1 | 大容量容器，接入联网存储 | `inventory-sorting` |

## 地图、路标与领地（5 条，另 1 条首版不做）

地图只记看见过的地表与洞穴，不显示未探索区域与敌对生物。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:map_chart` | 地图 | t0 | 手持展开地图界面，按区块缓存颜色与高度 | `map-waypoints` |
| `base:compass` | 指南针 | t0 | 指向出生点或选定路标 | `map-waypoints` |
| `base:waypoint_beacon` | 路标光柱 | t0 | 手动路标的世界显示，可关闭；也可设为队伍可见 | `map-waypoints` |
| `base:home_anchor` | 家标记 | t0 | 设置回家点的方块，每名玩家 1 个，回家需 10 秒不受伤的引导，冷却 10 分钟 | `claims-and-homes` |
| `base:claim_boundary` | 领地界碑 | t0 | 在地图界面圈地后显示区块边界的标记（补充），基础 16 区块，队伍共享额度；可放置的边界光柱，被圈区域内不能放置他人的界碑 | `claims-and-homes` |
| `base:team_banner` | 队伍旗（首版不做） | t0 | 加入或建立队伍的标志物；改为在队伍面板操作，不做物品 | `claims-and-homes` |

## 图层与权限（数据条目）（9 条）

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:layer_{ore,device,claim,deathpoint,cave,team}` | 地图图层 矿脉/设备/领地/死亡点/洞穴/队友 | G1/I2 | 矿脉只显示已探测到的矿床；设备图层异常标红；死亡点自动记最近 3 次；洞穴层按高度切片显示已走过的洞道；队友层显示在线队友的位置与朝向，离线不显示（后两项补充） | `map-waypoints` |
| `base:perm_{member,guest,other}` | 权限档 成员/访客/其他 | — | 成员全部权限，访客开门与用公共终端，其他只能看 | `claims-and-homes` |

## 界面功能（数据条目）（20 条）

没有物品形态，由客户端界面与服务端只读快照提供。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:ui_look_info` | 准星信息 | G0/I1 | 名称、挖掘需求、设备状态；潜行展开批次进度与供电；容器浮窗前 9 种物品 | `look-at-info` |
| `base:ui_recipe_lookup` | 配方查询 | G2 | 按玩家状态排序、配方树、缺口、速率计算与书签 | `recipe-lookup` |
| `base:ui_process_diagram` | 工艺流程图 | I1 | 下游流程图，副产物无去处标红 | `process-diagrams` |
| `base:ui_find_item` | 附近查找 | G3/I3 | 默认 Y 键，16 格内容器与设备，联网存储走授权终端；高亮 5 秒 | `find-item` |
| `base:ui_sort` | 排序与拖动放置 | G2 | 中键排序，左键均分，右键逐个，Shift 双击转移同种全部 | `inventory-sorting` |
| `base:ui_worktable_helper` | 工作台平均分配与清空 | G2 | 两个按钮，不做旋转 | `inventory-sorting` |
| `base:ui_use_in_inventory` | 背包内直接使用 | G2 | 背包、地图、指南可在背包界面右键直接打开 | `inventory-sorting` |
| `base:ui_pack_filter` | 背包捡拾过滤 | G3 | 最多 9 种过滤物品 | `backpacks` |
| `base:ui_darkness_option` | 夜晚亮度选项 | G1 | 标准、昏暗、漆黑，只能调低；标准夜晚户外最低 4、洞穴最低 2 | `night-darkness` |
| `base:ui_light_readout` | 亮度提示 | G3 | 准星信息显示此处亮度及是否会生成敌对生物 | `floodlights`、`look-at-info` |
| `base:ui_minimap` | 小地图 | G1 | 屏幕角落的当前区域缩略图，只显示已探索地表，不显示生物与他人；可关闭或缩放，路标与死亡点同步显示（补充） | `map-waypoints` |
| `base:ui_durability_bar` | 耐久条与护甲条 | G0 | 手持工具与已穿护甲的耐久、剩余改装槽；损坏时变灰；护甲值总和显示在背包界面（补充） | `look-at-info`、`modular-tools` |
| `base:ui_mob_info` | 生物信息 | G4 | 准星对准生物显示名称、血量、变种能力、精英词条与掉落；掉落只显示已被发现的（补充） | `look-at-info`、`mob-variants` |
| `base:ui_quick_stack` | 快速存放 | G3 | 一个按钮，把背包中与附近 16 格容器内已有的同类物品放进去，不动已锁槽位（补充） | `inventory-sorting` |
| `base:ui_lock_slot` | 槽位锁定 | G2 | 锁定背包槽位，排序、快速存放与一键转移都不动它，随存档保存（补充） | `inventory-sorting` |
| `base:ui_search_inventory` | 背包搜索 | G2 | 输入名称或标签高亮匹配物品，也适用于容器界面（补充） | `inventory-sorting`、`recipe-lookup` |
| `base:ui_claim_map` | 圈地界面 | G4 | 在地图界面按区块点选圈地、取消圈地，显示额度与他人领地；单人游戏隐藏（补充） | `claims-and-homes` |
| `base:ui_team_panel` | 队伍面板 | G4 | 创建、邀请、移出、调整成员权限档，显示共享额度与队伍路标；替代队伍旗（补充） | `claims-and-homes` |
| `base:ui_wand_mirror` | 延展杖对称模式 | G2 | 延展杖可设一个镜像轴，一次对称放置；不改变数量上限（补充） | `builder-wand` |
| `base:ui_blueprint_layers` | 蓝图层切换 | I2 | 投影显示全部、当前层、仅错误三档，按键上下移动当前层；缺料汇总列出每种方块的缺口（补充） | `blueprint-projection` |

## 隐含项与交界

1. 联网存储终端、总线与线缆属于 `industry-core` 与物流类；本类的查找与排序只通过它们读取库存。
2. 矿脉探测器和探测记录属于矿床篇，这里只留图层标识。
3. 指南书与任务书见 `content-guide.md`。
4. 门锁与钥匙放在 `content-building.md`，权限判断以本文件的权限档为准；队伍旗改为队伍面板，不做物品。
5. 小地图、耐久条等界面功能只读游戏数据，不推进模拟，单人与联机行为一致。
