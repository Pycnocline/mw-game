# 终局类内容清单（四）覆盖核对新增

**状态**　提案，待维护者确认。关联 #205。本文是 [content.md](content.md) 的分册，收录本轮逐个参考来源核对后补上的自有条目（第 12 节）与对应玩法循环（L53 到 L63）。核对过程、各来源取到的类别与有意不做见 [content-coverage.md](content-coverage.md)。id 约定、档位与来源写法沿用 [content.md](content.md)，来源栏统一写“查漏”（已有设计的缺口）或“提议”（需拍板的新机制，未拍板前不实现）。名称、档位和数值是占位。

新增 id 已与 `assets/packs/default/blocks.json` 及本仓库各 content 文件核对，全局唯一。

## 12. 查漏新增条目

### 12.1 物料胶囊（批量产物的转运）

解析炉与等离子配方一批能产出成千上万件固体物品。胶囊是可选的下游打包手段，不改变“出口满则暂停”的规则。只装固体物品，流体不装。

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:bulk_capsule_t5` … `_t7`（3 项） | 物料胶囊 | t5–t7 | 一件物品装入至多 32 种物品，总量上限依次 4,096、16,384、65,536 件；按住查看内容清单 | 提议 |
| `base:bulk_packer` | 打包器 | t5 | 接在产物出口后，把出口缓冲里的物品按设定顺序装入胶囊；默认关闭，需手动开启 | 提议 |
| `base:bulk_unpacker` | 拆包器 | t5 | 把胶囊按种类顺序以每秒 64 件释放进物流，胶囊空了自动回收 | 提议 |

### 12.2 手册、任务章与挑战奖杯

任务书与奖杯底座沿用工具类的系统，本类只新增终局章节与挑战，不重复通用类型。任务只用观察、制作、放置、抵达、交付五种目标，由游戏事件判定，不收缴物品。

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:endgame_manual` | 终局手册 | — | 随研究逐页解锁：五座结构的可投影结构图、本批预览计算器（输入档位得出功率、时长、耗量）、常见停机原因对照表 | 查漏 |
| `base:endgame_quest_chapter` | 任务章：终局 | — | 任务书里的一章，下列 12 项任务按建议顺序排列，不强制顺序 | 查漏 |
| `base:endgame_quest_first_sample` | 任务：取得首份区域样本 | — | 抵达型：到访一个区域并取芯 | 查漏 |
| `base:endgame_quest_first_resolve` | 任务：完成首批解析 | — | 交付型：解析炉完成一批并取走产物 | 查漏 |
| `base:endgame_quest_ignite` | 任务：点燃恒星核心 | — | 放置型：核心点着并保持 10 分钟 | 查漏 |
| `base:endgame_quest_first_hot_ingot` | 任务：产出首块热锭 | — | 制作型：熔炼舱产出一块星熔合金锭 | 查漏 |
| `base:endgame_quest_first_plasma` | 任务：产出首份等离子流 | — | 制作型：等离子舱出流 | 查漏 |
| `base:endgame_quest_first_catalyst` | 任务：完成首批催化 | — | 交付型：催化熔炉完成一批 | 查漏 |
| `base:endgame_quest_first_regen` | 任务：再生首批残液 | — | 观察型：看到残液还原为催化液 | 查漏 |
| `base:endgame_quest_vault_layers` | 任务：储能塔扩到四层 | — | 放置型：塔内同时装有四层 | 查漏 |
| `base:endgame_quest_first_particle` | 任务：收集首份星际微粒 | — | 制作型：收集器或阵列首次产出 | 查漏 |
| `base:endgame_quest_first_dense_core` | 任务：压成首颗致密核 | — | 制作型：任意一颗 | 查漏 |
| `base:endgame_quest_family_set` | 任务：点亮一个整族 | — | 观察型：图鉴里任一族全部点亮 | 查漏 |
| `base:endgame_quest_primal_order` | 任务：完成原初合金订单 | — | 交付型：终局最后一项 | 查漏 |
| `base:endgame_trophy_low_burn` | 奖杯：低档冶炼 | — | 挑战：燃烧档全程不超过 2 完成一块星熔合金锭；奖杯不提供属性 | 查漏 |
| `base:endgame_trophy_zero_waste` | 奖杯：零新增催化液 | — | 挑战：连续 20 批不调配新催化液，全靠再生 | 查漏 |
| `base:endgame_trophy_full_atlas` | 奖杯：图鉴全亮 | — | 挑战：13 颗致密核全部点亮 | 查漏 |
| `base:endgame_trophy_tower_full` | 奖杯：塔满 | — | 挑战：储能塔 8 层同时存满 | 查漏 |
| `base:endgame_trophy_steady_resolve` | 奖杯：稳定解析 | — | 挑战：解析炉连续 10 批无停机 | 查漏 |

### 12.3 储能塔补充

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:vault_flow_gate` | 能量流量闸 | t4 | 串在线缆上，按红石信号强度线性限定每秒通过量，信号 0 为全关，15 为全开 | 提议 |
| `base:fluid_flow_gate` | 流体流量闸 | t4 | 同上，串在管道上限定每秒流量；与物流类的流量元件同规则 | 提议 |
| `base:vault_signal_port` | 储能塔信号口 | t4 | 按存量占比输出红石信号强度 0 到 15，用来接报警灯或自动停产 | 查漏 |

### 12.4 恒星熔炉补充

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:star_forge_cosmetic_console` | 恒星外观台 | — | 纯外观：选恒星颜色预设、自转快慢、光晕大小；不耗燃料、不影响任何数值 | 查漏 |
| `base:star_forge_look_default` | 外观预设：默认 | — | 出厂预设，白金色 | 查漏 |
| `base:star_forge_look_rainbow` | 外观预设：七彩 | — | 颜色随批次进度循环；首批高温冶炼完成解锁 | 查漏 |
| `base:star_forge_look_ember` | 外观预设：余烬 | — | 暗红偏橙；首次点火解锁 | 查漏 |
| `base:star_forge_look_azure` | 外观预设：蔚蓝 | — | 蓝白色；燃烧档首次达到 3 解锁 | 查漏 |
| `base:star_forge_look_verdant` | 外观预设：翠绿 | — | 青绿色；首次产出等离子流解锁 | 查漏 |
| `base:star_forge_look_violet` | 外观预设：紫晕 | — | 紫色光晕；累计得到 10 点星痕解锁 | 查漏 |
| `base:star_forge_look_mono` | 外观预设：灰烬 | — | 单色灰；熄火一次后解锁 | 查漏 |
| `base:star_forge_look_dusk` | 外观预设：暮光 | — | 橙紫渐变；三环全部建成解锁 | 查漏 |
| `base:star_forge_up_ring2_license` | 升级节点：二环许可 | 点数 3 | 允许建造第 2 环；前置：已分配至少 5 点 | 提议 |
| `base:star_forge_up_ring3_license` | 升级节点：三环许可 | 点数 4 | 允许建造第 3 环；前置：二环许可 | 提议 |
| `base:star_forge_up_parity` | 升级节点：均势并行 | 点数 3 | 所有舱并行 × (1 + 已分配点数 ÷ 10)，向下取整 | 提议 |
| `base:star_forge_up_ledger_boost` | 升级节点：账本加速 | 点数 2 | 批数里程碑阈值降为每 4,000 批；前置：时长缩减一 | 提议 |
| `base:star_forge_up_shard_export` | 升级节点：星痕外送 | 点数 3 | 允许把 1 点星痕兑换成 1 枚星痕结晶；前置：三环许可 | 提议 |
| `base:star_mark_crystal` | 星痕结晶 | t7 | 兑换后的实物；原初稳定芯与原初汇聚芯各另耗 2 枚，兑换不可逆 | 提议 |
| `base:deco_star_forge_graviton_panel` | 引流装饰板 | — | 外观：恒星熔炉环段外侧的流线型板，不参与结构 | 查漏 |
| `base:deco_star_forge_phonon_conduit` | 导热装饰管 | — | 外观：环段之间的发光导管，不传热 | 查漏 |

### 12.5 解析炉补充

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:resolver_parallel_unit` | 并行单元 | t7 | 提议：解析炉可加装至多 4 个，每个使同时处理的样本数 +1，功率同步按 +1 计；炉工作中不可取回，取回后回到物品栏 | 提议 |
| `base:resolver_output_sorter` | 产物分拣口 | t5 | 按样本产出表把各产物分到最多 8 个出口，每个出口一份过滤列表；某出口满时整批暂停并写明是哪个出口 | 查漏 |

### 12.6 压缩补充

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:dense_progress_board` | 压缩进度看板 | — | 按材料显示进度条、近 10 分钟吸收速率与预计达标时间，可贴墙 | 查漏 |

### 12.7 结构外观补充

沿用 `content-items.md` 第 10 节的规则：装饰块不参与结构成形，也不能替代外壳。

| id | 名称 | 档位 | 一句话作用 | 来源 |
| --- | --- | --- | --- | --- |
| `base:deco_star_ceramic_cracked` | 裂纹耐星陶瓷砖 | — | 陶瓷砖的旧损外观 | 查漏 |
| `base:deco_star_ceramic_chiseled` | 雕纹耐星陶瓷块 | — | 带浮雕的陶瓷块，作柱头或墙腰线 | 查漏 |
| `base:deco_star_ceramic_overgrown` | 苔覆耐星陶瓷砖 | — | 带苔藓的陶瓷砖，作废弃遗迹风格 | 查漏 |
| `base:deco_stellar_alloy_grate` | 星熔合金格栅 | — | 通风与走道 | 查漏 |
| `base:deco_catalyst_alloy_grate` | 催化合金格栅 | — | 通风与走道 | 查漏 |

本节合计 52 项（胶囊按展开后的 3 个 id 计）。

| 小节 | 条目数 |
| --- | ---: |
| 12.1 物料胶囊 | 5 |
| 12.2 手册、任务章与奖杯 | 19 |
| 12.3 储能塔 | 3 |
| 12.4 恒星熔炉 | 17 |
| 12.5 解析炉 | 2 |
| 12.6 压缩 | 1 |
| 12.7 结构外观 | 5 |
| 合计 | 52 |

其中“提议”条目 14 项（胶囊 5、两个流量闸 2、星痕节点 5、星痕结晶 1、并行单元 1），其余 38 项为“查漏”。

## 玩法循环 L53 到 L63

| 编号 | 循环名 | 起点 | 步骤涉及的 id | 产出与反馈 | 解锁档位 |
| --- | --- | --- | --- | --- | --- |
| L53 | 批量产物打包转运 | 一批产物太多，物流跟不上 | `base:resolver_output_port` → `base:bulk_packer` → `base:bulk_capsule_t5` / `base:bulk_capsule_t6` / `base:bulk_capsule_t7` → `base:bulk_unpacker` | 出口缓冲里的固体物品装进胶囊，一件带走，到站点由拆包器按固定顺序释放；打包默认关闭，关闭时仍按“出口满则暂停” | t5 起 |
| L54 | 手册与任务章推进 | 第一次接触终局设备 | `base:endgame_manual` → `base:endgame_quest_chapter` → `base:endgame_quest_first_sample` / `base:endgame_quest_first_resolve` / `base:endgame_quest_ignite` / `base:endgame_quest_first_hot_ingot` / `base:endgame_quest_first_plasma` / `base:endgame_quest_first_catalyst` / `base:endgame_quest_first_regen` / `base:endgame_quest_vault_layers` / `base:endgame_quest_first_particle` / `base:endgame_quest_first_dense_core` / `base:endgame_quest_family_set` / `base:endgame_quest_primal_order` | 手册随研究翻页；12 项任务各完成时弹一次通知，奖励不替代任何必需首件，任务书与里程碑勋章不重复提示 | t3 起 |
| L55 | 挑战奖杯 | 老玩家想要新目标 | `base:endgame_trophy_low_burn` / `base:endgame_trophy_zero_waste` / `base:endgame_trophy_full_atlas` / `base:endgame_trophy_tower_full` / `base:endgame_trophy_steady_resolve` → `base:deco_medal_case` | 五项挑战只记录事实与达成时间，不提供属性，奖杯摆在展台上 | t5 起 |
| L56 | 储能塔限流与信号 | 想让塔先供关键线路、塔快空时自动减产 | `base:vault_port_tN` → `base:vault_flow_gate` / `base:fluid_flow_gate` → `base:vault_signal_port` → 报警灯 | 流量闸用红石信号线性限流；信号口按存量占比输出 0 到 15；耗尽时刻仍由收支面板显示 | t4 起 |
| L57 | 恒星外观定制 | 想改恒星样子 | `base:star_forge_cosmetic_console` → `base:star_forge_look_default` / `base:star_forge_look_rainbow` / `base:star_forge_look_ember` / `base:star_forge_look_azure` / `base:star_forge_look_verdant` / `base:star_forge_look_violet` / `base:star_forge_look_mono` / `base:star_forge_look_dusk` → `base:deco_star_forge_graviton_panel` / `base:deco_star_forge_phonon_conduit` | 预设由各自的首次事件解锁；换预设立即生效，不耗燃料、不影响数值 | t6 |
| L58 | 里程碑扩展与星痕外送 | 想要更多星痕点 | `base:star_forge_upgrade_console` → `base:star_forge_up_ledger_boost` → `base:star_forge_up_shard_export` → `base:star_mark_crystal` → `base:primal_stabilizer_core` / `base:primal_converge_core` | 在燃料与批数两条进度之外，补上“累计耗电”（每累计 2,000,000 单位得 1 点）与“加工种类”（每首次加工一种新材料得 1 点，上限 12）两条；星痕结晶兑换不可逆，先在控制台二次确认 | t7 |
| L59 | 环许可与均势并行 | 想扩建第 2、3 环 | `base:star_forge_up_ring2_license` → `base:star_forge_up_ring3_license` → `base:star_forge_ring_tN` → `base:star_forge_up_parity` | 环的数量由星痕点解锁，不改已有环位规则；均势并行按已分配点数加成，空闲时免费重置 | t6 到 t7 |
| L60 | 等离子分档 | 燃烧档 3 以上加工等离子 | `base:star_forge_plasma_bay` → `base:star_forge_fluid_in` → `base:star_forge_plasma_out` → `base:plasma_stream` | 提议：k = 3 只做单步等离子；k = 4 开放多步；k = 5 开放高阶，控制台列出每档可做配方，不够档时写明“差几档” | t7 |
| L61 | 产物分拣与并行扩建 | 解析炉产物种类多、想加快批次 | `base:resolver_output_port` → `base:resolver_output_sorter` → `base:resolver_parallel_unit` → `base:resolver_status_panel` | 分拣口按过滤把各产物送到对应箱；并行单元加装后功率面板同步加；炉工作中不可拆 | t5 到 t7 |
| L62 | 压缩进度看板 | 想知道哪种材料拖后腿 | `base:dense_compressor` → `base:dense_progress_board` → `base:dense_overflow_tap` → `base:dense_atlas_terminal` | 看板显示每种材料的进度、速率和达标预计，告诉玩家下一步该增产哪条线 | t5 |
| L63 | 废墟风结构外观 | 想把结构做成旧遗迹或工业风 | `base:deco_star_ceramic_cracked` / `base:deco_star_ceramic_chiseled` / `base:deco_star_ceramic_overgrown` / `base:deco_stellar_alloy_grate` / `base:deco_catalyst_alloy_grate` | 纯装饰，不参与结构成形，不触发任何检查 | t6 起 |
