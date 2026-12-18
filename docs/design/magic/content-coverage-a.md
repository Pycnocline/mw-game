# 魔法类详细内容清单（四）覆盖核对补充：传输、设施、区域、研究

**状态**　提案，待维护者确认。关联 #205。本篇为 content.md 的分册，含第 12 至 15 节；总览、玩法循环与取舍见 [`content.md`](content.md)，逐模组核对结果见 [`content-audit.md`](content-audit.md)。列含义、id 约定同总览。本轮新增条目全部为提议，数值待维护者确认后回写到来源篇。

## 12. 谐质传输与网络补充

谐质管道、网络端口与打包物流的补充。复用已有 `base:essence_pipe` 的逐段限速与满仓规则。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:essence_pump` | 谐质泵 | t1 | 装在谐质管道上，沿箭头方向主动推送，每秒至多 20 谐；不改变逐段限速与满仓规则（提议） | `essence-network-storage` |
| `base:essence_mirror` | 谐质镜 | t2 | 成对放置，同区 32 格内的两面镜之间视作一段谐质管道，每秒 10 谐，不跨区（提议） | `remote-interaction-devices` |
| `base:essence_tank_label` | 谐罐标签 | t1 | 贴在谐罐上锁定只接收一种谐质，防止误灌；清空后可更换（提议） | `infusion-interface` |
| `base:essence_tank_linked` | 同频谐罐 | t2 | 同区同频码至多 4 罐共享库存，总容量 256 谐，规则同频码共享箱（提议） | `knowledge-conversion` |
| `base:essence_import_port` | 谐质导入口 | t1 | 按白名单从相邻谐罐抽入网络，每秒上限 20 谐，可设保留量（提议） | `essence-network-storage` |
| `base:essence_export_port` | 谐质导出口 | t1 | 把网络里的谐质放入相邻谐罐直到设定目标量，每秒上限 20 谐（提议） | `essence-network-storage` |
| `base:essence_extract_pattern` | 析谐样板 | t3 | 记录“对某物品析谐”，网络缺某谐质时自动对库存里的废料下单析谐（提议） | `essence-network-storage` |
| `base:essence_terminal_portable` | 便携谐质终端 | t3 | 手持，距存储网络 64 格内可读存量、预览缺口并下单，不耗能（提议） | `essence-network-storage` |
| `base:essence_auto_workbench` | 自动谐工作台 | t2 | 按样板自动完成谐工作台配方，谐质取自供给口，缺项暂停并说明（提议） | `essence-network-storage` |
| `base:essence_generator_t2` | 谐能发电机 2 级 | t2 | 仍只烧“炽”、每谐 4 能量，吞吐提高到每秒至多 6 谐，总能量比不变（提议） | `essence-power-bridge` |
| `base:parcel_packer` | 打包机 | t2 | 把设定的一批物品（至多 8 种、每种 64 件）打成 1 个包裹，在管道里只占 1 格（提议） | `automation-arms` |
| `base:parcel_unpacker` | 拆包机 | t2 | 把包裹还原为原清单物品，输出口满则暂停并保留包裹（提议） | `automation-arms` |
| `base:parcel` | 包裹 | — | 打包机产物，记录内容清单的数据物品，不可堆叠，不可嵌套（提议） | `automation-arms` |

## 13. 设施与机器补充

发生器、光束线路、自动合成、整备与调谐类设备。沿用能级档位；所有新设备默认保护全部输出。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:slow_transmuter` | 缓转台 | t1 | 无需供电，每 10 秒把相邻 8 格内的一个方块按配方转换一次（如泥土转草地）；配方为数据（提议） | `ritual-circles` |
| `base:compost_burner` | 腐料炉 | t1 | 烧有机废料，每件 15 能量、每秒至多 1 件；与反应釜争用废料，间距规则同灰渣炉（提议） | `flower-mana-network` |
| `base:leaf_burner` | 落叶炉 | t1 | 烧树叶、树苗与枯草，每件 6 能量、每秒至多 2 件；间距规则同灰渣炉（提议） | `flower-mana-network` |
| `base:lattice_core` | 元胞阵核 | t3 | 在 13×13 平面内按邻居数规则逐代演化活格，存活满 5 代的活格每代产 4 能量；每区至多 1 台（提议） | `flower-mana-network` |
| `base:lattice_cell` | 活格 | t3 | 阵内的方块，玩家手摆初始图形，演化中死亡的格自动移除；纯布局玩法，无随机（提议） | `flower-mana-network` |
| `base:beam_detector` | 光束探测器 | t1 | 贴在光束中继旁，输出该线路当前传输量的 0-15 信号（提议） | `flower-mana-network` |
| `base:beam_lens_long` | 远射透镜 | t2 | 装入光束中继，每段最长由 12 格改为 24 格，损耗由 1/20 改为 1/10（提议） | `flower-mana-network` |
| `base:beam_sink` | 光束泄放口 | t1 | 吞掉线路末端多余的能量，避免回堵，不产生任何效果（提议） | `flower-mana-network` |
| `base:beam_turntable` | 光束转台 | t2 | 每收到一次信号脉冲，把所载中继转 22.5 度，用于自动切换线路（提议） | `flower-mana-network` |
| `base:relay_reader` | 中继读数口 | t2 | 绑定设备某面，输出其内部库存占比的 0-15 信号，供贴不上比较器的设备使用（提议） | `remote-interaction-devices` |
| `base:crafting_crate` | 自动合成箱 | t2 | 3×3 配方格加输出格，材料齐备即合成，只做已解锁的有序配方，不含谐质配方（提议） | `automation-arms` |
| `base:stasis_crate` | 保鲜箱 | t2 | 27 格，箱内物品不腐烂不变质；放入的食物不能被反应釜自动取用，需手动取出（提议） | `life-essence-altar` |
| `base:life_altar_portable` | 便携祭坛 | t2 | 小型灌注装置，储量 2,000 毫升、灌注每秒 10 毫升，无符文位，可整体搬运（提议） | `life-essence-altar` |
| `base:herb_distillery` | 药草蒸馏器 | t2 | 2 束药草加 100 毫升水蒸成 1 份药草精，每次 8 秒、每秒 8 能（提议） | `ritual-circles` |
| `base:clay_jar` | 陶罐 | t0 | 手工烧成，装 1,000 毫升一种液体，首件阶段暂存水与生质（提议） | `life-essence-altar` |
| `base:mortar_pestle` | 研钵 | t0 | 手持，把药草束或晶体碾成谐粉，不耗能，效率低于机器（提议） | `essence-research` |
| `base:ritual_planner` | 法阵规划杖 | t1 | 手持，选半径后在地面投影刻线位置与缺项，不放置方块（提议） | `ritual-circles` |
| `base:node_tuner_cap` | 容量调谐件 | t3 | 插入谐场核基座，该核改为上限 +800、恢复 +1，替换原加成（提议） | `node-crafting` |
| `base:node_tuner_regen` | 恢复调谐件 | t3 | 插入谐场核基座，该核改为上限 +200、恢复 +6，替换原加成（提议） | `node-crafting` |
| `base:temp_platform` | 谐台踏板 | t2 | 手持放置一块半透明踏板，存在 60 秒后消失，每次耗 1 流（提议） | `remote-interaction-devices` |

## 14. 区域装置、仪式与祭坛补充

区域装置继续按生质账户记账，仪式继续只做有益范围效果。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:area_grower` | 区域催长装置 | t2 | 范围内每 10 秒随机让 1 株作物推进 1 个生长阶段，每次从生质账户扣 3 毫升（提议） | `life-essence-altar` |
| `base:area_placer` | 区域放置装置 | t3 | 从相邻容器取方块，按预设卡在 9×9×9 范围内补缺，缺料暂停（提议） | `life-essence-altar` |
| `base:area_leveler` | 区域整地装置 | t3 | 按设定高度整平范围内地形，多余方块进容器，缺料暂停并说明（提议） | `life-essence-altar` |
| `base:ritual_clear` | 仪式：晴空 | t1 | 一阶；范围内 10 分钟无降水，只作用于范围；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:ritual_timber` | 仪式：伐林 | t2 | 二阶；范围内成熟树木一次性采伐成原木并回种树苗；仪式配方数据而非物品（提议） | `ritual-circles` |
| `base:life_altar_rune_orb` | 宝珠符文 | t3 | 生质账户上限每枚 +10%，至多 4 枚生效（提议） | `life-essence-altar` |

## 15. 研究、图鉴与里程碑

研究项为数据标识；里程碑为数据标识，只做提示与解锁图鉴条目，不发奖励。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:harmony_guide` | 谐学图鉴 | t0 | 手持图鉴，按已登记样本与已解锁研究显示条目、玩法教程与缺口提示（提议） | `essence-research` |
| `base:research_essence_transport` | 研究项：谐质传输 | — | 解锁谐质泵、谐质镜、导入口、导出口、谐罐标签、同频谐罐（数据标识） | `essence-research` |
| `base:research_craft_auto` | 研究项：自动合成 | — | 解锁自动谐工作台、自动合成箱、打包机、拆包机、析谐样板、便携终端（数据标识） | `essence-research` |
| `base:research_field_tune` | 研究项：谐场调谐 | — | 解锁容量与恢复调谐件、第二级谐能发电机（数据标识） | `essence-research` |
| `base:research_lattice` | 研究项：元胞发电 | — | 解锁元胞阵核与活格、腐料炉、落叶炉、缓转台（数据标识） | `essence-research` |
| `base:research_alloy` | 研究项：谐合金 | — | 解锁谐合金锭、谐金线与谐金布、多用工具（数据标识） | `essence-research` |
| `base:research_harmony_wood` | 研究项：谐木与谐植 | — | 解锁谐木、谐植种子、谐肥与研钵之外的进阶配方（数据标识） | `essence-research` |
| `base:research_sigil` | 研究项：生质刻印 | — | 解锁六种刻印、便携祭坛、宝珠符文（数据标识） | `essence-research` |
| `base:research_area_adv` | 研究项：区域装置进阶 | — | 解锁区域催长、放置、整地装置与晴空、伐林仪式、法阵规划杖（数据标识） | `essence-research` |
| `base:research_distill` | 研究项：药草蒸馏 | — | 解锁药草蒸馏器、药草精与新增熬釜基料（数据标识） | `essence-research` |
| `base:research_tool_adv` | 研究项：野外进阶 | — | 解锁新增棒头、护甲与工具模块、收纳袋、护符（数据标识） | `essence-research` |
| `base:milestone_first_extract` | 里程碑：首次析谐 | — | 首次析出谐谱，解锁图鉴首页条目（数据标识，提议） | `essence-research` |
| `base:milestone_first_infuse` | 里程碑：首件注谐 | — | 完成第一件注谐产物（数据标识，提议） | `essence-research` |
| `base:milestone_first_wand` | 里程碑：首根谐导棒 | — | 装配出第一根谐导棒（数据标识，提议） | `essence-research` |
| `base:milestone_network` | 里程碑：谐质联网 | — | 第一次把谐质并入存储网络并完成一单（数据标识，提议） | `essence-research` |
| `base:milestone_field_core` | 里程碑：造核 | — | 放置第一个谐场核（数据标识，提议） | `essence-research` |
| `base:milestone_altar` | 里程碑：祭坛启用 | — | 完成第一次生质灌注（数据标识，提议） | `essence-research` |
| `base:milestone_ritual` | 里程碑：首场仪式 | — | 完成第一场仪式（数据标识，提议） | `essence-research` |
| `base:milestone_stable_run` | 里程碑：稳定运转 | — | 任一注谐台连续 10 小时无失稳计数（数据标识，提议） | `essence-research` |
