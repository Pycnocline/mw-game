# 终局类内容清单（二）耗材、材料、奖励与装饰

**状态**　提案，待维护者确认。关联 #164。本文是 [content.md](content.md) 的分册，收录第 6 到 11 节：催化液与燃料、致密核、终局材料、蓝图与奖励、装饰、总览。id 约定见 `content.md`，结构与设备见 [content-structures.md](content-structures.md)，循环见 [content-loops.md](content-loops.md)。来源栏写法与分册（一）相同。

## 6. 催化液、燃料与耗材

全部为耗材或流体。流体以毫升记账。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catalyst_precursor_t4` … `_t7`（4 项） | 催化前体 | t4–t7 | 调配催化液的基础原料，每档一种 | 终局 03 |
| `base:catalyst_fluid_t4` … `_t7`（4 项） | 催化液 | t4–t7 | 每批消耗，常规 1,000 毫升、汇聚 600 毫升 | 终局 03 |
| `base:catalyst_residue_t4` … `_t7`（4 项） | 催化残液 | t4–t7 | 每批产出常规 900、汇聚 570 毫升，可再生 | 终局 03 |
| `base:catalyst_regen_agent` | 再生补料 | t6 | 再生槽每次还原消耗的少量补料 | 终局 03 |
| `base:star_fuel_feedstock` | 星核燃料原料 | t6 | 合成星核燃料的原料 | 补全 |
| `base:star_core_fuel` | 星核燃料 | t6 | 恒星核心每分钟耗 10 × k² 份 | 终局 02 |
| `base:resolver_medium_gas` | 轻质工质气体 | t5 | 解析炉每批 20,000 升 | 终局 01 |
| `base:resolver_medium_hot` | 高温工质 | t5 | 每批返还 16,000 升，可发电或冷却 | 终局 01 |
| `base:stellar_particle` | 星际微粒 | t7 | 微粒收集器的产出；用途提议见 `content.md` 占位项提议 C：合成星核燃料、调配 t7 催化前体、制作原初部件 | 终局 05 |

## 7. 压缩介质：致密核与图鉴

id 规则 `dense_core_<材料名>`，一种材料一颗；族共 6 个，每族至少 1 颗才能合成原初合金。目标数量是占位值，修订提议见 `content.md` 占位项提议 B；新材料按同规则追加。致密核不进普通库存分类，按图鉴显示。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:dense_core_iron` | 铁致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_copper` | 铜致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_tin` | 锡致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_zinc` | 锌致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_lead` | 铅致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_nickel` | 镍致密核 | — | 族：基础金属；目标 10,000 份 | 终局 05 |
| `base:dense_core_gold` | 金致密核 | — | 族：稀有金属；目标 2,000 份 | 终局 05 |
| `base:dense_core_quartz` | 石英致密核 | — | 族：晶体；目标 5,000 份 | 终局 05 |
| `base:dense_core_red_crystal` | 红晶致密核 | — | 族：晶体；目标 5,000 份 | 终局 05 |
| `base:dense_core_basalt` | 玄武岩粉致密核 | — | 族：矿物；目标 5,000 份 | 终局 05 |
| `base:dense_core_sulfur` | 硫致密核 | — | 族：矿物；目标 5,000 份 | 终局 05 |
| `base:dense_core_resin` | 树脂致密核 | — | 族：聚合物；目标 5,000 份 | 终局 05 |
| `base:dense_core_coal` | 煤致密核 | — | 族：能源物质；目标 10,000 份 | 终局 05 |

## 8. 终局材料与组件

三种合金按形态规则展开：`<材料>_<dust|tiny_dust|ingot|plate|rod|wire|gear|tube|molten>`，对应粉、碎粉、锭、板、杆、线、齿轮、管、熔融，微份见工业核心篇材料表。其余材料只列已被配方用到的形态。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stellar_alloy_dust` | 星熔合金粉 | t7 | 星熔合金的粉形态 | 终局 02 |
| `base:stellar_alloy_tiny_dust` | 星熔合金碎粉 | t7 | 星熔合金的碎粉形态 | 终局 02 |
| `base:stellar_alloy_ingot` | 星熔合金锭 | t7 | 星熔合金的锭形态；加工档 7，锭为热锭，恒星熔炉产出 | 终局 02 |
| `base:stellar_alloy_plate` | 星熔合金板 | t7 | 星熔合金的板形态 | 终局 02 |
| `base:stellar_alloy_rod` | 星熔合金杆 | t7 | 星熔合金的杆形态 | 终局 02 |
| `base:stellar_alloy_wire` | 星熔合金线 | t7 | 星熔合金的线形态 | 终局 02 |
| `base:stellar_alloy_gear` | 星熔合金齿轮 | t7 | 星熔合金的齿轮形态 | 终局 02 |
| `base:stellar_alloy_tube` | 星熔合金管 | t7 | 星熔合金的管形态 | 终局 02 |
| `base:stellar_alloy_molten` | 星熔合金熔融 | t7 | 星熔合金的熔融形态 | 终局 02 |
| `base:catalyst_alloy_dust` | 催化合金粉 | t6 | 催化合金的粉形态 | 终局 03 |
| `base:catalyst_alloy_tiny_dust` | 催化合金碎粉 | t6 | 催化合金的碎粉形态 | 终局 03 |
| `base:catalyst_alloy_ingot` | 催化合金锭 | t6 | 催化合金的锭形态；加工档 6，催化熔炉主产物，用于炉衬与再生槽 | 终局 03 |
| `base:catalyst_alloy_plate` | 催化合金板 | t6 | 催化合金的板形态 | 终局 03 |
| `base:catalyst_alloy_rod` | 催化合金杆 | t6 | 催化合金的杆形态 | 终局 03 |
| `base:catalyst_alloy_wire` | 催化合金线 | t6 | 催化合金的线形态 | 终局 03 |
| `base:catalyst_alloy_gear` | 催化合金齿轮 | t6 | 催化合金的齿轮形态 | 终局 03 |
| `base:catalyst_alloy_tube` | 催化合金管 | t6 | 催化合金的管形态 | 终局 03 |
| `base:catalyst_alloy_molten` | 催化合金熔融 | t6 | 催化合金的熔融形态 | 终局 03 |
| `base:primal_alloy_dust` | 原初合金粉 | t7 | 原初合金的粉形态 | 终局 05 |
| `base:primal_alloy_tiny_dust` | 原初合金碎粉 | t7 | 原初合金的碎粉形态 | 终局 05 |
| `base:primal_alloy_ingot` | 原初合金锭 | t7 | 原初合金的锭形态；加工档 7，集齐致密核加一份超高温材料合成 | 终局 05 |
| `base:primal_alloy_plate` | 原初合金板 | t7 | 原初合金的板形态 | 终局 05 |
| `base:primal_alloy_rod` | 原初合金杆 | t7 | 原初合金的杆形态 | 终局 05 |
| `base:primal_alloy_wire` | 原初合金线 | t7 | 原初合金的线形态 | 终局 05 |
| `base:primal_alloy_gear` | 原初合金齿轮 | t7 | 原初合金的齿轮形态 | 终局 05 |
| `base:primal_alloy_tube` | 原初合金管 | t7 | 原初合金的管形态 | 终局 05 |
| `base:primal_alloy_molten` | 原初合金熔融 | t7 | 原初合金的熔融形态 | 终局 05 |
| `base:star_ceramic_dust` | 耐星陶瓷粉 | t6 | 矿物，外壳与炉衬的原料 | 终局 02 |
| `base:star_ceramic_ingot` | 耐星陶瓷锭 | t6 | 烧结成耐极高温的外壳件 | 终局 02 |
| `base:dense_lattice_ingot` | 致密晶块 | t7 | 晶体，压缩环与储能层的骨架 | 终局 05 |
| `base:dense_lattice_plate` | 致密切片 | t7 | 晶体切片，储能层与外壳衬板 | 终局 04 |
| `base:void_glass_plate` | 真空玻璃板 | t6 | 观察窗与高温外壳的透明件 | 补全 |
| `base:plasma_stream` | 等离子流 | t7 | 等离子舱的流体产物 | 终局 02 |
| `base:plasma_condensate` | 等离子凝液 | t7 | 等离子流冷凝后的可运输流体 | 终局 02 |
| `base:primal_ring_core` | 原初环芯 | t7 | 解析炉三级环与恒星熔炉第三环的最后一级部件 | 终局 05 |
| `base:primal_stabilizer_core` | 原初稳定芯 | t7 | 储能塔第 8 层与稳定器的最后一级部件 | 终局 05 |
| `base:primal_converge_core` | 原初汇聚芯 | t7 | 汇聚阵列的最后一级部件 | 终局 05 |
| `base:primal_cell_core` | 原初单元芯 | t7 | 收集阵列第 n 个以后单元的最后一级部件 | 终局 05 |

## 9. 终局物品、蓝图与奖励

蓝图是大型结构的投影图纸，不凭空发放结构件。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:blueprint_resolver` | 解析炉蓝图 | — | 研究后得到，投影结构并列缺料清单 | 终局 01 |
| `base:blueprint_star_forge` | 恒星熔炉蓝图 | — | 同上 | 终局 02 |
| `base:blueprint_catalyst_forge` | 催化熔炉蓝图 | — | 同上 | 终局 03 |
| `base:blueprint_vault` | 储能塔蓝图 | — | 同上 | 终局 04 |
| `base:blueprint_particle_array` | 收集阵列蓝图 | — | 同上 | 终局 05 |
| `base:dense_atlas_stamp_base_metal` | 基础金属族印章 | — | 基础金属族集齐时获得的纪念物 | 补全 |
| `base:dense_atlas_stamp_rare_metal` | 稀有金属族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_crystal` | 晶体族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_mineral` | 矿物族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_polymer` | 聚合物族印章 | — | 同上 | 补全 |
| `base:dense_atlas_stamp_energy` | 能源物质族印章 | — | 同上 | 补全 |
| `base:primal_medal` | 终局勋章 | — | 首次完成原初合金订单时获得，进度句号 | 终局 05 |
| `base:medal_resolver` | 解析炉勋章 | — | 提议：首次完成一批解析时获得，纯纪念物 | 提议 |
| `base:medal_star_forge` | 恒星熔炉勋章 | — | 提议：首次点火并完成一批熔炼时获得，纯纪念物 | 提议 |
| `base:medal_catalyst_forge` | 催化熔炉勋章 | — | 提议：首次完成一批并再生全部残液时获得，纯纪念物 | 提议 |
| `base:medal_vault` | 储能塔勋章 | — | 提议：首次把一层储能塔存满时获得，纯纪念物 | 提议 |
| `base:medal_particle_array` | 收集阵列勋章 | — | 提议：收集阵列首次产出星际微粒时获得，纯纪念物 | 提议 |

## 10. 装饰方块

前缀 `deco_`。装饰块不参与结构成形，也不能替代外壳。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:deco_star_ceramic_block` | 耐星陶瓷块 | — | 结构外观与建筑 | 补全 |
| `base:deco_star_ceramic_pillar` | 耐星陶瓷柱 | — | 承重外观柱 | 补全 |
| `base:deco_star_ceramic_brick` | 耐星陶瓷砖 | — | 墙面 | 补全 |
| `base:deco_void_glass_block` | 真空玻璃块 | — | 透明建筑块 | 补全 |
| `base:deco_resolver_walkway` | 解析炉走道 | — | 环形结构的检修走道 | 补全 |
| `base:deco_star_lamp` | 星光灯 | — | 高亮度光源 | 补全 |
| `base:deco_vault_plinth` | 储能塔基座 | — | 塔身装饰基座 | 补全 |
| `base:deco_vault_pillar` | 储能塔装饰柱 | — | 塔身装饰柱 | 补全 |
| `base:deco_catalyst_pipe_frame` | 催化管架 | — | 暴露管线的外观框架 | 补全 |
| `base:deco_catalyst_glow_conduit` | 催化发光管 | — | 装饰导管，发光 | 补全 |
| `base:deco_primal_alloy_block` | 原初合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_primal_alloy_grate` | 原初合金格栅 | — | 通风与走道 | 补全 |
| `base:deco_stellar_alloy_block` | 星熔合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_catalyst_alloy_block` | 催化合金块 | — | 九锭压成的储物与建筑块 | 补全 |
| `base:deco_dense_core_pedestal` | 致密核展台 | — | 摆放一颗致密核 | 补全 |
| `base:deco_dense_atlas_wall` | 图鉴展墙 | — | 按族陈列致密核与印章 | 补全 |
| `base:deco_resolver_ring_lamp` | 解析炉环灯带 | — | 环形结构的灯带，亮度随批次进度外观变化，不参与结构 | 查漏 |
| `base:deco_resolver_pillar` | 解析炉装饰柱 | — | 环外的承重外观柱 | 查漏 |
| `base:deco_star_forge_sun_model` | 恒星模型 | — | 纯展示的小型发光恒星，不耗燃料、不产热 | 查漏 |
| `base:deco_star_forge_catwalk` | 恒星熔炉栈桥 | — | 环段之间的外观走桥 | 查漏 |
| `base:deco_catalyst_display_tank` | 催化展示罐 | — | 透明展示罐，只摆设，不存流体 | 查漏 |
| `base:deco_vault_core_model` | 储能核心模型 | — | 展示用核心，不存能量，不参与结构 | 查漏 |
| `base:deco_particle_dish` | 收集天线盘 | — | 收集阵列旁的外观天线 | 查漏 |
| `base:deco_primal_alloy_pillar` | 原初合金柱 | — | 九锭压成的承重外观柱 | 查漏 |
| `base:deco_medal_case` | 勋章陈列柜 | — | 陈列终局勋章与各族印章 | 查漏 |

## 11. 总览与辅助

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:endgame_overview_screen` | 终局总览屏 | — | 提议：只读屏，一页汇总五类结构的状态与原因：燃料可烧时长、催化液与残液库存、储能存量与耗尽时刻、微粒进度、解析炉批次进度；可接报警灯，读数来源与电力篇监控共用接口 | 提议 |
