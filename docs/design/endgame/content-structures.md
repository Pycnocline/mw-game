# 终局类内容清单（一）结构与设备

**状态**　提案，待维护者确认。关联 #164。本文是 [content.md](content.md) 的分册，收录第 1 到 5 节：五座终局结构的控制器、部件、接口和配套设备。id 约定、数量汇总、占位项提议、有意不做和待拍板问题在 `content.md`；每个 id 所在的玩法循环在 [content-loops.md](content-loops.md)。

来源栏的写法：设计篇编号表示设计里直接写出；“补全”是上一版为结构成形补上的；“查漏”是本轮对照参考内容补上的自有条目；“提议”是本轮新提出、需要维护者拍板的条目。

## 1. 天体解析炉（终局 01）

结构件前缀 `resolver_`。结构等级即控制器与外壳的 `_tN` 后缀，不低于样本等级才能处理该样本。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:resolver_controller_t3` … `_t7`（5 项） | 解析炉控制器 | t3–t7 | 检查结构并开工，保存余量与批次进度；结构等级不低于样本等级才能处理 | 终局 01 |
| `base:resolver_shell_t3` … `_t7`（5 项） | 解析炉外壳 | t3–t7 | 封闭结构的外壳格，等级须与控制器一致 | 终局 01 |
| `base:resolver_ring_frame` | 环形骨架 | — | 承载三类环的环形底座，决定环位数量 | 补全 |
| `base:resolver_compress_ring_t1` … `_t3`（3 项） | 压缩环 | 部件级 1–3 | 同时处理的样本数为环级 c | 终局 01 |
| `base:resolver_lag_ring_t1` … `_t3`（3 项） | 时滞环 | 部件级 1–3 | 每批时长 600 秒 ÷ (1 + t)；0 级即不安装 | 终局 01 |
| `base:resolver_stab_ring_t1` … `_t3`（3 项） | 稳定环 | 部件级 1–3 | 产出率 70% + 10% × s；0 级即不安装 | 终局 01 |
| `base:resolver_sample_port` | 样本入口 | — | 输入区域样本，按订单预留 | 终局 01 |
| `base:resolver_output_port` | 产物出口 | — | 输出样本产出表中的各项产物，按默认保护检查容量 | 终局 01 |
| `base:resolver_medium_in` | 工质入口 | — | 接入轻质工质气体，每批 20,000 升 | 终局 01 |
| `base:resolver_medium_out` | 高温工质出口 | — | 输出完工返还的 16,000 升高温工质 | 终局 01 |
| `base:resolver_medium_mixer` | 工质调制器 | t5 | 用基础气体调配轻质工质气体，是每批 20,000 升的来源 | 查漏 |
| `base:resolver_medium_tank` | 工质罐 | t5 | 存放轻质工质气体，容量不低于一批 20,000 升，防止与其他气体混装 | 查漏 |
| `base:resolver_hot_tank` | 高温工质罐 | t5 | 承接工质出口，空间不足时解析炉不开新批 | 查漏 |
| `base:resolver_energy_port_t3` … `_t7`（5 项） | 解析炉能量口 | t3–t7 | 接入供电，运行功率每秒 1,000 × (1 + c + t + s) | 终局 01 |
| `base:resolver_status_panel` | 解析炉状态面板 | — | 显示批次进度、产物余量、工质损耗与缺口原因 | 补全 |
| `base:resolver_sample_archive` | 样本档案终端 | — | 列出已取样的区域、样本等级、样本产出表与累计产出，订单预览据此指出缺哪种样本 | 查漏 |
| `base:core_drill_t1` … `_t7`（7 项） | 区域取芯钻 | t1–t7 | 人在现场从区域取得区域样本，钻头等级对应可取样本等级 | 终局 01 |
| `base:region_sample_t1` … `_t7`（7 项） | 区域样本 | t1–t7 | 代表一个区域的样本，等级随区域运载等级；具体区域由区域资源表以数据变体声明 | 终局 01 |
| `base:sample_case` | 样本盒 | — | 随身保存多份样本并防止不同区域样本混放 | 补全 |
| `base:hot_medium_cooler` | 高温工质冷却器 | t4 | 把高温工质冷却回轻质工质气体，供循环使用 | 终局 01 |
| `base:hot_medium_generator` | 高温工质发电机 | t5 | 用高温工质发电，降低解析炉的净耗能（归电力类） | 终局 01 |

## 2. 恒星熔炉（终局 02）

结构件前缀 `star_forge_`。核温 5,000 + 2,000 × k 度，k 为 1 到 5 的燃烧档。星痕升级节点的 id 前缀为 `star_forge_up_`，节点效果和点数是占位值，待评审；本类的提议（前置关系与分支）见 `content.md` 占位项提议 A。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:star_forge_core_controller` | 恒星核心控制器 | t6 | 检查结构、保存燃烧档、余量与星痕进度 | 终局 02 |
| `base:star_forge_core` | 恒星核心 | t6 | 中心方块，持续消耗星核燃料产生核温 | 终局 02 |
| `base:star_forge_core_shell` | 核心约束外壳 | t6 | 包住核心的高温外壳格 | 终局 02 |
| `base:star_forge_ring_t1` … `_t3`（3 项） | 环段 | 环 1–3 | 每环提供 2 个模块位，环数 1 到 3 | 终局 02 |
| `base:star_forge_module_socket` | 模块位底座 | — | 环上的挂接位，装一个舱 | 终局 02 |
| `base:star_forge_smelt_bay` | 熔炼舱 | t6 | 并行 4 × k，处理高温冶炼配方 | 终局 02 |
| `base:star_forge_molten_bay` | 熔融舱 | t6 | 并行 2 × k，直接产出熔融金属，跳过热锭冷却 | 终局 02 |
| `base:star_forge_plasma_bay` | 等离子舱 | t7 | k ≥ 3 才能工作，并行 k，处理等离子配方 | 终局 02 |
| `base:star_forge_final_bay` | 终局合成舱 | t7 | 提议：k = 5 且已开放终局配方许可才能工作，并行 1，只处理最终材料配方 | 提议 |
| `base:star_forge_fuel_port` | 燃料口 | — | 送入星核燃料，按余量规则连续扣除 | 终局 02 |
| `base:star_fuel_synthesizer` | 星核燃料合成器 | t6 | 用星核燃料原料与星际微粒合成星核燃料，配方见 content.md 占位项提议 C | 查漏 |
| `base:star_fuel_depot` | 燃料储仓 | t6 | 缓存星核燃料，按当前燃烧档显示可烧时长，向燃料口供料，断供前提前报警 | 查漏 |
| `base:star_forge_item_in` | 物品入口 | — | 舱的固体原料入口 | 补全 |
| `base:star_forge_item_out` | 物品出口 | — | 舱的固体产物出口 | 补全 |
| `base:star_forge_fluid_in` | 流体入口 | — | 舱的流体原料入口（等离子原料等） | 补全 |
| `base:star_forge_molten_out` | 熔融出口 | — | 熔融舱的熔融金属出口 | 终局 02 |
| `base:star_forge_plasma_out` | 等离子出口 | — | 等离子舱的等离子产物出口 | 补全 |
| `base:plasma_condenser` | 等离子冷凝器 | t7 | 把等离子流冷凝成等离子凝液，便于运输与存放 | 查漏 |
| `base:plasma_vaporizer` | 等离子汽化器 | t7 | 把等离子凝液还原为等离子流，供等离子配方使用 | 查漏 |
| `base:plasma_tank` | 等离子罐 | t7 | 存放等离子流或凝液，防止与其他流体混装 | 查漏 |
| `base:star_forge_hot_out` | 热锭出口 | — | 高温锭只能送入冷却位，不进普通仓库 | 终局 02 |
| `base:star_forge_energy_port_t6` … `_t7`（2 项） | 熔炉能量口 | t6–t7 | 接入供电 | 补全 |
| `base:star_forge_ignitor` | 点火器 | — | 熄火后再点火，先付 100 份燃料 | 终局 02 |
| `base:star_forge_burn_console` | 燃烧档控制台 | — | 选择燃烧档 k，显示核温、燃料消耗与各舱门槛 | 终局 02 |
| `base:star_forge_upgrade_console` | 星痕升级台 | — | 显示两条里程碑进度，分配星痕点，空闲时免费重置 | 终局 02 |
| `base:star_forge_up_smelt_parallel` | 升级节点：熔炼舱并行 | 点数 3 | +k | 终局 02 |
| `base:star_forge_up_molten_parallel` | 升级节点：熔融舱并行 | 点数 3 | +k | 终局 02 |
| `base:star_forge_up_plasma_parallel` | 升级节点：等离子舱并行 | 点数 4 | +1 | 终局 02 |
| `base:star_forge_up_fuel_saving_1` | 升级节点：燃料节约一 | 点数 2 | 每分钟耗量 −5% | 终局 02 |
| `base:star_forge_up_fuel_saving_2` | 升级节点：燃料节约二 | 点数 3 | 每分钟耗量再 −5% | 终局 02 |
| `base:star_forge_up_heat_boost` | 升级节点：核温增益 | 点数 3 | 核温 +500 度 | 终局 02 |
| `base:star_forge_up_cycle_cut_1` | 升级节点：时长缩减一 | 点数 2 | 批时长 −10% | 终局 02 |
| `base:star_forge_up_cycle_cut_2` | 升级节点：时长缩减二 | 点数 3 | 批时长再 −10% | 终局 02 |
| `base:star_forge_up_ignite_saving` | 升级节点：点火优化 | 点数 1 | 重新点火费用 −50 份 | 终局 02 |
| `base:star_forge_up_mark_boost` | 升级节点：里程碑加速 | 点数 4 | 燃料里程碑阈值降为每 800 份 | 终局 02 |
| `base:star_forge_up_heat_recycle` | 升级节点：余热回收 | 点数 2 | 换档过渡期不额外耗燃料 | 终局 02 |
| `base:star_forge_up_final_license` | 升级节点：终局配方许可 | 点数 5 | 开放最终材料配方 | 终局 02 |

## 3. 催化熔炉与再生设备（终局 03）

结构件前缀 `catalyst_forge_`。催化液的等级写在配方里，对应炉温档位。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:catalyst_forge_controller` | 催化熔炉控制器 | t7 | 检查结构，开工时锁定常规或汇聚模式 | 终局 03 |
| `base:catalyst_forge_shell` | 催化熔炉外壳 | t6 | 封闭外壳格 | 终局 03 |
| `base:catalyst_forge_coil_t6` … `_t7`（2 项） | 催化加热线圈 | t6–t7 | 满足极高的炉温要求，等级对应催化液档位上限 | 终局 03 |
| `base:catalyst_forge_item_in` | 物品入口 | — | 固体原料入口 | 终局 03 |
| `base:catalyst_forge_item_out` | 物品出口 | — | 产物出口 | 终局 03 |
| `base:catalyst_forge_catalyst_in` | 催化液入口 | — | 从催化液罐取每批用量 | 终局 03 |
| `base:catalyst_forge_residue_out` | 残液出口 | — | 把残液送往再生槽或残液罐，满则不开新批 | 终局 03 |
| `base:catalyst_forge_energy_port_t6` … `_t7`（2 项） | 催化熔炉能量口 | t6–t7 | 接入供电 | 补全 |
| `base:catalyst_forge_preview_panel` | 订单预览面板 | — | 列出每批催化液、返还、净损耗与再生槽负荷 | 终局 03 |
| `base:catalyst_converge_array` | 汇聚阵列 | t7 | 安装后允许汇聚模式：催化液 600、功率与并行 ×2 | 终局 03 |
| `base:catalyst_regenerator` | 再生槽 | t6 | 把残液 1:1 还原为催化液，每秒 100 毫升，另耗少量补料 | 终局 03 |
| `base:catalyst_brewer` | 催化液调配器 | t5 | 用基础原料从催化前体制备新催化液 | 终局 03 |
| `base:catalyst_hand_flask` | 手制催化瓶 | t4 | 首件阶段手工制备少量催化液的容器 | 终局 03 |
| `base:catalyst_tank` | 催化液罐 | t5 | 存放催化液，防止与其他流体混装 | 补全 |
| `base:catalyst_residue_tank` | 残液罐 | t5 | 存放残液，空间不足时熔炉不开新批 | 终局 03 |
| `base:catalyst_drain_valve` | 残液排放阀 | t5 | 提议：手动把残液放入空罐或手制瓶，不销毁；用于解除残液罐满造成的停工 | 提议 |

## 4. 分层储能塔（终局 04）

结构件前缀 `vault_`。第 n 层容量为 1,000,000,000 × 4^(n−1)，n 取 1 到 8。基础储能柜与阵列单元归电力类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:vault_core` | 储能塔核心 | — | 结构的中心，保存存量，结构失效时存量不丢 | 终局 04 |
| `base:vault_layer_t1` … `_t8`（8 项） | 储能层 | 层 1–8 | 第 n 层放 `vault_layer_tn`，每加一层容量 ×4，存量不变 | 终局 04 |
| `base:vault_stabilizer` | 稳定器 | — | 核心四个方向各放一个；缺失时停止输入输出并提示坐标 | 终局 04 |
| `base:vault_port_t3` … `_t7`（5 项） | 储能塔能量口 | t3–t7 | 单独声明输入或输出，有供电等级和每秒速率上限 | 终局 04 |
| `base:vault_shell` | 储能塔外壳 | — | 封闭外壳格 | 补全 |
| `base:vault_panel` | 收支面板 | — | 显示存量、容量、60 秒净流入、充满或耗尽时刻 | 终局 04 |
| `base:vault_charge_dock` | 储能塔充电坞 | t5 | 从塔内存量给手持电池与带电装备充电，不占能量口 | 查漏 |

## 5. 致密压缩与微粒收集设备（终局 05）

前缀 `dense_`、`particle_`。每台压缩机每秒吸收 100 份，收集器每 300 秒产出 1 份星际微粒。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:dense_compressor` | 致密压缩机 | t5 | 按材料各记进度，轮流吸收，达标产出致密核 | 终局 05 |
| `base:dense_overflow_tap` | 溢出分流口 | — | 接在产线溢出端，把过剩材料引向压缩机 | 终局 05 |
| `base:dense_atlas_terminal` | 致密图鉴终端 | — | 按族显示致密核点亮情况与所需材料 | 终局 05 |
| `base:dense_core_shelf` | 致密核架 | — | 存放致密核，不占普通库存分类；原初合金订单从架上预留，取回即放入物品栏 | 查漏 |
| `base:dense_core_unsealer` | 致密核解封器 | t5 | 提议：把一颗致密核还原为其目标数量的一部分材料，图鉴点亮不因解封熄灭，比例见占位项提议 B | 提议 |
| `base:particle_collector` | 微粒收集器 | t5 | 单台，供电，每 300 秒 1 份星际微粒，断电暂停保留进度 | 终局 05 |
| `base:particle_array_controller` | 收集阵列控制器 | t6 | 检查结构，并行等于收集单元数 | 终局 05 |
| `base:particle_array_shell` | 收集阵列外壳 | t6 | 封闭外壳格 | 终局 05 |
| `base:particle_array_cell` | 收集单元 | t6 | 每个并行 +1，功率同步增加 | 终局 05 |
| `base:particle_array_output` | 收集阵列出口 | — | 输出星际微粒 | 终局 05 |
| `base:particle_array_energy_port` | 收集阵列能量口 | t6 | 接入供电 | 补全 |
