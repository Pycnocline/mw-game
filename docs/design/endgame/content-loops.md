# 终局类内容清单（三）玩法循环

**状态**　提案，待维护者确认。关联 #164。本文是 [content.md](content.md) 的分册，把本类全部玩法按循环列出，每条一行：循环名、起点、步骤涉及的 id、产出与反馈、解锁档位。设备与材料的定义在 [content-structures.md](content-structures.md) 与 [content-items.md](content-items.md)。

**写法**

- id 末尾写 `_tN` 表示该组的全部档位或级别，例如 `base:resolver_shell_tN` 即 `_t3` 到 `_t7`。末尾写 `_*` 表示同前缀的整组，例如 `base:dense_core_*` 是第 7 节全部致密核。
- 失败与中止一律是暂停或停机，不销毁玩家财产，不爆炸，订单上写明原因与缺口，已预留的料不扣。
- 档位按[决策 0004](../../decisions/0004-progression.md)的 t0 到 t7。“首件、稳定、规模”对应各设计篇的接入成长路线。
- 全部 id 至少出现在一条循环里。纯装饰块集中在 L40，不属于任何生产循环。
- 蓝图的制作、投影和缺料清单沿用 `../tools/content-building.md` 的蓝图与投影标记，本类只新增五张结构蓝图。

## A. 天体解析炉

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L01 | 区域取芯 | 玩家亲自到访某区域 | `base:core_drill_tN` → `base:region_sample_tN` → `base:sample_case` → `base:resolver_sample_archive` | 取得区域样本，样本盒按区域分格不混放，档案记下已取样区域与样本等级；解析炉不取代第一次到访 | t1 到 t7，钻头等级对应区域运载等级 |
| L02 | 解析炉建造 | 研究得到蓝图后投影 | `base:blueprint_resolver` → `base:resolver_ring_frame` → `base:resolver_controller_tN` → `base:resolver_shell_tN` → `base:resolver_energy_port_tN` → `base:resolver_sample_port` → `base:resolver_output_port` → `base:resolver_medium_in` → `base:resolver_medium_out` | 缺格清单逐项消失，成形后控制器报告结构等级；等级低于样本等级时拒绝处理并写明差几级 | t3 到 t7 |
| L03 | 工质备料 | 解析炉缺轻质工质气体 | 基础气体 → `base:resolver_medium_mixer` → `base:resolver_medium_gas` → `base:resolver_medium_tank` → `base:resolver_medium_in` | 工质罐存满一批 20,000 升以上；订单预览显示工质缺口 | t5 |
| L04 | 解析批次 | 把区域样本放入样本入口 | `base:region_sample_tN` → `base:resolver_sample_port` → `base:resolver_compress_ring_tN` / `base:resolver_lag_ring_tN` / `base:resolver_stab_ring_tN` → `base:resolver_output_port` → `base:resolver_status_panel` | 按产出率交付各项产物，不足一份的部分留作千分之一份余量并随存档保存；面板显示批次进度与余量 | t3，首件为一级压缩环加零级其余环 |
| L05 | 工质回收 | 一批完工返还高温工质 | `base:resolver_medium_out` → `base:resolver_hot_tank` → `base:resolver_medium_hot` → `base:hot_medium_cooler` → `base:resolver_medium_gas` / `base:hot_medium_generator` | 16,000 升高温工质冷却回轻质气体再入罐，或送去发电冲抵耗能；差额 4,000 升单列为工质损耗 | t4 冷却、t5 发电 |
| L06 | 环升级 | 想缩短批时长或提高产出率 | `base:resolver_compress_ring_tN` / `base:resolver_lag_ring_tN` / `base:resolver_stab_ring_tN` → `base:primal_ring_core` → `base:resolver_status_panel` | 面板对比升级前后时长、功率与每批耗能；三级环的最后一级部件需要原初环芯 | t3 到 t7 |
| L07 | 批量供样 | 远方前哨现场批量取芯 | `base:core_drill_tN` → `base:sample_case` → `base:region_sample_tN` → `base:resolver_compress_ring_tN` | 三级压缩环同时处理三份样本，单份耗能降到首件的十二分之五 | t5 以上，规模供应 |
| L08 | 解析缺口与中止 | 订单无法开工或中途断电 | `base:resolver_status_panel` → `base:resolver_hot_tank` / `base:resolver_sample_port` / `base:resolver_energy_port_tN` | 出口罐空间不足写“缺多少升空间”、缺样本写缺哪一种、供电不足写缺口；断电进度停住、恢复后继续，样本和工质不扣 | t3 |

## B. 恒星熔炉

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L09 | 熔炉建造 | 研究得到蓝图后投影 | `base:blueprint_star_forge` → `base:star_forge_core_controller` → `base:star_forge_core` → `base:star_forge_core_shell` → `base:star_forge_ring_tN` → `base:star_forge_module_socket` → `base:star_forge_energy_port_tN` | 结构成形，环数决定模块位数；核心外壳缺格时不允许点火 | t6，首件一环 |
| L10 | 燃料备料 | 需要星核燃料 | `base:star_fuel_feedstock` + `base:stellar_particle` → `base:star_fuel_synthesizer` → `base:star_core_fuel` → `base:star_fuel_depot` | 储仓显示按当前燃烧档可烧多久；微粒来自 L41 与 L42 | t6 |
| L11 | 点火 | 核心熄火，准备开工 | `base:star_forge_ignitor` → `base:star_core_fuel` → `base:star_forge_fuel_port` → `base:star_forge_burn_console` | 先付 100 份燃料点着核心，控制台显示核温、每分钟耗量与各舱门槛 | t6 |
| L12 | 持续供燃 | 核心已点着 | `base:star_fuel_depot` → `base:star_forge_fuel_port` → `base:star_core_fuel` → `base:star_forge_burn_console` | 每分钟 10 × k² 份连续扣除，不足一份的部分留作余量；与模块是否工作无关，储仓断供前提前报警 | t6 |
| L13 | 燃烧档调度 | 订单需要更高核温或更快完工 | `base:star_forge_burn_console` → `base:star_forge_smelt_bay` / `base:star_forge_molten_bay` / `base:star_forge_plasma_bay` | 换档立即生效，只影响此后开工的批次；舱门槛不足时写“核温不足多少度”或“需要燃烧档 3” | t6 |
| L14 | 高温冶炼订单 | 下达需要超高温的冶炼订单 | `base:star_forge_item_in` → `base:star_forge_smelt_bay` → `base:star_forge_hot_out` → `base:star_forge_item_out` | 并行 4 × k 批同时进行；热锭只能送入冷却位，不进普通仓库 | t6，核温 7,000 度起 |
| L15 | 熔融直出 | 下游直接需要熔融金属 | `base:star_forge_item_in` → `base:star_forge_molten_bay` → `base:star_forge_molten_out` | 并行 2 × k，跳过热锭冷却，熔融金属送去浇铸 | t6 |
| L16 | 等离子加工 | 燃烧档不低于 3 | `base:star_forge_fluid_in` → `base:star_forge_plasma_bay` → `base:star_forge_plasma_out` → `base:plasma_stream` | 并行 k；产出等离子流送入配方或下一步冷凝 | t7 |
| L17 | 等离子运输与存放 | 等离子要离开熔炉 | `base:plasma_stream` → `base:plasma_condenser` → `base:plasma_condensate` → `base:plasma_tank` → `base:plasma_vaporizer` → `base:plasma_stream` | 流冷凝成凝液经管道运到别处，用时再汽化；罐内标明是流还是凝液，不混装 | t7 |
| L18 | 星痕升级 | 累计里程碑得到星痕点 | `base:star_forge_upgrade_console` → `base:star_forge_up_*` | 两条进度条显示下一点的剩余量；分配、改配与空闲时免费重置；节点提议见 content.md 占位项提议 A | t6 |
| L19 | 终局材料合成 | 终局配方许可已开放，燃烧档 5 | `base:star_forge_up_final_license` → `base:star_forge_final_bay` → `base:star_forge_item_in` / `base:star_forge_fluid_in` → `base:star_forge_item_out` | 提议：并行 1 的最终材料配方，订单预览显示核温、燃料与许可门槛 | t7 |
| L20 | 熄火与重新点火 | 燃料耗尽、手动熄火或长期不用 | `base:star_forge_burn_console` → `base:star_forge_ignitor` → `base:star_core_fuel` → `base:star_forge_up_ignite_saving` / `base:star_forge_up_heat_recycle` | 熄火后再点要先付燃料；在制批次停住不丢；点火优化与余热回收降低换档与重燃成本 | t6 |
| L21 | 星熔合金加工 | 熔炼舱产出星熔合金锭 | `base:star_forge_hot_out` → `base:stellar_alloy_ingot` → `base:stellar_alloy_dust` / `base:stellar_alloy_tiny_dust` / `base:stellar_alloy_plate` / `base:stellar_alloy_rod` / `base:stellar_alloy_wire` / `base:stellar_alloy_gear` / `base:stellar_alloy_tube` / `base:stellar_alloy_molten` | 按形态规则展开各形态，供终局部件与设备配方；星熔合金锭同时担任原初合金所需的超高温材料，待确认 | t7 |

## C. 催化熔炉

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L22 | 熔炉建造 | 研究得到蓝图后投影 | `base:blueprint_catalyst_forge` → `base:catalyst_forge_controller` → `base:catalyst_forge_shell` → `base:catalyst_forge_coil_tN` → `base:catalyst_forge_energy_port_tN` → `base:catalyst_forge_item_in` → `base:catalyst_forge_item_out` | 成形后检查炉温是否达到线圈要求；线圈等级决定可用催化液档位上限 | t6 到 t7 |
| L23 | 首件手制 | 没有任何催化液 | `base:catalyst_precursor_tN` → `base:catalyst_hand_flask` → `base:catalyst_fluid_tN` | 手工得到少量催化液，够开第一批；残液先储存不再生 | t4 |
| L24 | 催化液调配 | 催化液库存不足 | `base:catalyst_precursor_tN` → `base:catalyst_brewer` → `base:catalyst_fluid_tN` → `base:catalyst_tank` | 新催化液只能从基础原料制备；罐上标明档位，不与其他流体混装 | t5 |
| L25 | 常规批次 | 下达催化熔炉订单 | `base:catalyst_forge_catalyst_in` → `base:catalyst_forge_controller` → `base:catalyst_forge_item_in` → `base:catalyst_forge_item_out` → `base:catalyst_forge_residue_out` → `base:catalyst_residue_tN` → `base:catalyst_residue_tank` | 每批耗 1,000 毫升、返残液 900 毫升，净损耗 100 毫升；预览写明每批用量与净损耗 | t6 |
| L26 | 残液再生 | 残液罐里有残液 | `base:catalyst_residue_tank` → `base:catalyst_regenerator` + `base:catalyst_regen_agent` → `base:catalyst_fluid_tN` → `base:catalyst_tank` | 1:1 还原，每秒 100 毫升，另耗少量补料；预览指出“第几批将等待催化液” | t6 |
| L27 | 汇聚模式 | 富余电力想换材料 | `base:catalyst_converge_array` → `base:catalyst_forge_preview_panel` → `base:catalyst_forge_controller` | 开工时锁定；催化液 600、功率与并行 ×2，净损耗降到 30 毫升；预览同时比较两组参数 | t7 |
| L28 | 订单预览与启动库存 | 下单前核对 | `base:catalyst_forge_preview_panel` → `base:catalyst_tank` → `base:catalyst_regenerator` | 列出每批催化液、返还、净损耗、再生槽负荷与启动所需库存 | t6 |
| L29 | 残液满与手动排放 | 残液罐空间不足，熔炉不开新批 | `base:catalyst_residue_tank` → `base:catalyst_forge_preview_panel` → `base:catalyst_drain_valve` → `base:catalyst_hand_flask` | 订单写“残液缺多少毫升空间”，催化液不扣；提议：玩家可手动放出残液到空罐，不销毁 | t5 |
| L30 | 催化合金加工 | 催化熔炉产出催化合金锭 | `base:catalyst_forge_item_out` → `base:catalyst_alloy_ingot` → `base:catalyst_alloy_dust` / `base:catalyst_alloy_tiny_dust` / `base:catalyst_alloy_plate` / `base:catalyst_alloy_rod` / `base:catalyst_alloy_wire` / `base:catalyst_alloy_gear` / `base:catalyst_alloy_tube` / `base:catalyst_alloy_molten` | 用于炉衬、再生槽和线圈，催化熔炉自己的升级也靠它自举 | t6 |

## D. 分层储能塔

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L31 | 储能塔建造 | 储能阵列容量不够终局设备峰值 | `base:blueprint_vault` → `base:vault_core` → `base:vault_shell` → `base:vault_stabilizer` → `base:vault_layer_tN` → `base:vault_port_tN` | 存量保留、并网设置不变；缺稳定器时停止输入输出并提示坐标 | t3 到 t7 |
| L32 | 加层扩容 | 订单预览提示中途缺电 | `base:vault_layer_tN` → `base:dense_lattice_plate` → `base:primal_stabilizer_core` → `base:vault_panel` | 每加一层容量 ×4，存量不变；第 8 层与稳定器的最后一级部件需要原初稳定芯 | t3 起，第 8 层 t7 |
| L33 | 拆层保护 | 想收回一层 | `base:vault_layer_tN` → `base:vault_panel` | 存量高于拆后容量时拒绝并写“先放出多少能量”，不丢能量也不爆炸 | t3 |
| L34 | 收支调度 | 下达高功率终局订单前 | `base:vault_panel` → `base:vault_port_tN` | 显示存量、容量、60 秒净流入、充满或耗尽时刻；订单预览读取耗尽时刻，决定何时开工 | t3 |
| L35 | 结构失效与恢复 | 稳定器被拆或缺失 | `base:vault_stabilizer` → `base:vault_panel` → `base:vault_core` | 停止输入输出、存量不变、提示缺失坐标；放回即恢复 | t3 |
| L36 | 充电坞充电 | 手持电池与带电装备没电 | `base:vault_charge_dock` → `base:vault_core` → `base:vault_panel` | 从塔内存量充电，不占能量口；面板净流入包含充电坞的取用 | t5 |

## E. 致密压缩与收集

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L37 | 溢出消化 | 产线末端材料过剩塞满仓库 | `base:dense_overflow_tap` → `base:dense_compressor` → `base:dense_core_*` | 每台每秒最多吸收 100 份，多种材料轮流吸收，各自累计进度，切换输入不清零；达标产出 1 颗，多余计入下一颗 | t5，首件一台压缩机 |
| L38 | 图鉴点亮 | 获得第一颗致密核 | `base:dense_atlas_terminal` → `base:dense_core_*` | 按族点亮，未获得的显示所需材料与目标数量；族共 6 个 | t5 |
| L39 | 归档与取回 | 致密核需要存放，或订单需要取用 | `base:dense_core_shelf` → `base:dense_atlas_terminal` → `base:dense_core_unsealer` | 致密核存架不占普通库存；订单从架上预留，取回放入物品栏；提议：解封只返还一部分材料，图鉴不熄灭 | t5 |
| L40 | 族集齐与展示 | 一个族的致密核集齐 | `base:dense_atlas_stamp_*` → `base:deco_dense_core_pedestal` → `base:deco_dense_atlas_wall` → `base:deco_medal_case` | 获得该族印章，展墙与展台摆放；纯装饰与展示块见下方 L52 | t5 |
| L41 | 微粒单台收集 | 想要星际微粒 | `base:particle_collector` → `base:stellar_particle` | 每 300 秒 1 份，断电暂停并保留进度 | t5 |
| L42 | 收集阵列扩建 | 单台太慢，用电力换时间 | `base:blueprint_particle_array` → `base:particle_array_controller` → `base:particle_array_shell` → `base:particle_array_cell` → `base:particle_array_energy_port` → `base:particle_array_output` → `base:primal_cell_core` | 每多一个收集单元并行加 1、功率同步增加；一台收集器约够维持燃烧档 1，见占位项提议 C | t6 |
| L43 | 原初合金订单 | 想做终局部件 | `base:dense_atlas_terminal` + `base:dense_core_shelf` + `base:stellar_alloy_ingot` → `base:primal_alloy_ingot` → `base:primal_alloy_dust` / `base:primal_alloy_tiny_dust` / `base:primal_alloy_plate` / `base:primal_alloy_rod` / `base:primal_alloy_wire` / `base:primal_alloy_gear` / `base:primal_alloy_tube` / `base:primal_alloy_molten` | 每族至少 1 颗致密核加一份超高温材料；缺族写“缺第几族致密核几颗”，不扣料，补入后同刻开工 | t7 |
| L44 | 终局部件升级 | 终局设备想升到最后一级 | `base:primal_alloy_ingot` → `base:primal_ring_core` / `base:primal_stabilizer_core` / `base:primal_converge_core` / `base:primal_cell_core` → `base:primal_medal` | 原初合金制成四类最后一级部件；首次完成原初合金订单得终局勋章，进度句号 | t7 |

## F. 跨结构

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L45 | 外壳建材烧结 | 结构的外壳与炉衬缺料 | `base:star_ceramic_dust` → `base:star_ceramic_ingot` → `base:dense_lattice_ingot` → `base:void_glass_plate` | 烧结成耐极高温的外壳件、晶体骨架与透明观察窗，供各结构外壳与炉衬配方 | t6 到 t7 |
| L46 | 蓝图研究与获取 | 想建某座终局结构 | `base:blueprint_resolver` / `base:blueprint_star_forge` / `base:blueprint_catalyst_forge` / `base:blueprint_vault` / `base:blueprint_particle_array` | 研究后得到图纸，投影结构并列缺料清单，不凭空发放结构件 | t3 到 t7，随结构 |
| L47 | 勋章收集 | 每座结构的第一次里程碑 | `base:medal_resolver` / `base:medal_star_forge` / `base:medal_catalyst_forge` / `base:medal_vault` / `base:medal_particle_array` → `base:deco_medal_case` | 提议：五枚结构勋章加终局勋章，纯纪念与展示，不影响任何数值 | t3 到 t7 |
| L48 | 总览与告警 | 想一页看清全部终局结构 | `base:endgame_overview_screen` → `base:resolver_status_panel` / `base:star_forge_burn_console` / `base:catalyst_forge_preview_panel` / `base:vault_panel` | 提议：汇总燃料可烧时长、催化液与残液、存量与耗尽时刻、微粒进度，可接报警灯 | t5 |
| L49 | 存档与读档 | 玩家中途存档 | `base:resolver_controller_tN` / `base:star_forge_core_controller` / `base:catalyst_forge_controller` / `base:vault_core` / `base:dense_compressor` / `base:particle_collector` | 解析炉余量、燃烧档与星痕进度、催化液进度、储能存量、压缩进度与轮转位置、收集进度都随存档保存；读档后不重复产出 | t3 起 |
| L50 | 终局储存块 | 锭多到需要压成块 | `base:deco_primal_alloy_block` / `base:deco_stellar_alloy_block` / `base:deco_catalyst_alloy_block` | 九锭压成一块，可拆回九锭，兼作建筑块 | t6 到 t7 |
| L51 | 外壳与结构的外观改造 | 想让结构更好看而不影响成形 | `base:deco_star_ceramic_block` / `base:deco_star_ceramic_pillar` / `base:deco_star_ceramic_brick` / `base:deco_void_glass_block` / `base:deco_vault_plinth` / `base:deco_vault_pillar` | 装饰块不参与结构成形，也不能替代外壳；外壳缺格仍会报缺口 | t6 |
| L52 | 纯装饰与展示 | 建造外观 | `base:deco_resolver_walkway` / `base:deco_resolver_ring_lamp` / `base:deco_resolver_pillar` / `base:deco_star_lamp` / `base:deco_star_forge_sun_model` / `base:deco_star_forge_catwalk` / `base:deco_catalyst_pipe_frame` / `base:deco_catalyst_glow_conduit` / `base:deco_catalyst_display_tank` / `base:deco_vault_core_model` / `base:deco_particle_dish` / `base:deco_primal_alloy_grate` / `base:deco_primal_alloy_pillar` | 纯装饰：只提供外观与光源，不耗电、不存物、不触发任何结构检查 | t6 起 |
