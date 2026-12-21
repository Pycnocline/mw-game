# endgame-cls-structure-2 分片

恒星熔炉控制台、催化熔炉与再生设备、分层储能塔部件、致密压缩与微粒收集阵列的结构件，共 41 项（登记册 29 条展开），全部是方块（class `structure`）。规则见 `mw_endgame::endgame_cls_structure_2` 的四个子模块 `forge`、`catalyst`、`vault`、`dense`；推进沿用 `star_core`、`catalyst`、`vault_tower`、`archive`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；储能层为层号，储能塔能量口为供电等级 |
| `provisional` | 说明列写“提议”的残液排放阀、致密核解封器为 true，其余 false |
| `fields.structure` | 所属结构：`star_forge`、`catalyst_forge`、`vault`、`dense`、`particle` |
| `fields.role` | 角色：console、controller、shell、coil、port、panel、array、machine、valve、core、layer、stabilizer、terminal、cell |
| `fields.ignite_fuel` | 点火器：熄火后再点火先付 100 份 |
| `fields.burn_levels` | 燃烧档范围 1 到 5 |
| `fields.locks_mode_on_start` | 催化熔炉控制器开工时锁定的模式 |
| `fields.catalyst_tier_cap` | 线圈对应的催化液档位上限 |
| `fields.ml_per_batch` / `catalyst_ml_per_batch` | 每批催化液：常规 1,000、汇聚 600 毫升 |
| `fields.power_multiplier` / `parallel_multiplier` | 汇聚阵列：功率与并行 ×2 |
| `fields.residue_to_catalyst` / `ml_per_s` | 再生槽：残液 1:1 还原，每秒 100 毫升 |
| `fields.destroys` | 残液排放阀不销毁残液 |
| `fields.layer` / `capacity_units` / `capacity_multiplier` | 储能层：第 n 层容量 1,000,000,000 × 4^(n−1)，每加一层 ×4，存量不变 |
| `fields.per_core` / `on_missing` | 稳定器：核心四个方向各一个，缺失时停止输入输出并提示坐标 |
| `fields.supply_tier` / `rate_cap_per_s` | 储能塔能量口：供电等级与每秒速率上限（`pending`） |
| `fields.window_s` | 收支面板窗口 60 秒 |
| `fields.absorb_per_s` / `slot_ms` | 致密压缩机每秒 100 份，每 10 毫秒一份 |
| `fields.refund_percent_of_target` | 解封返还目标数量的 50%（提议 B） |
| `fields.seconds_per_particle` | 微粒收集器每 300 秒 1 份 |

无 `fields.recipes`：说明列没有给出任何配方的输入数量与耗时。

## 待设计

- 催化液调配器的输入输出配比、基础原料与催化前体的内容：说明列只写“用基础原料从催化前体制备”，`ratio` 为 `pending`。
- 再生槽“另耗少量补料”的种类与数量：未给，`extra_feed` 为 `pending`。
- 催化加热线圈：把“等级对应催化液档位上限”读作线圈 tN 允许 N 档以内的催化液（`coil_allows`），“极高的炉温要求”的具体度数未给。
- 储能塔能量口：各等级每秒速率上限未给，`Port::cap_per_s` 由接线时按等级表传入。
- 稳定器“核心四个方向”：按东南西北紧邻核心的各一格实现（`STABILIZER_OFFSETS`），若摆放距离不同需维护者确认。
- 溢出分流口接口与缓冲容量、收集单元的功率增量、微粒收集器耗电功率：未给，无规则代码。
- 残液排放阀、致密核解封器是提议项，未拍板前不应开放；解封后致密核数量与图鉴的关系：图鉴按族点亮，`Atlas` 不会熄灭，解封只返还材料。
- 星痕升级台的“两条里程碑”按燃料和批数实现，点数分配用 `star_upgrades::Tree`。

## 接线时需要

- 方块登记、贴图与界面（点火器、控制台、面板、终端）。
- 结构成形层：`assemble_array` 按方块标识检查收集阵列；储能层号交给 `layers_from_placed`；稳定器位置交给 `apply_stabilizers`。
- 存档：恒星核心的存档用 `Core::save` 与 `Tree`（见 #640 的 `save_core`）；催化熔炉用 `catalyst::Forge::save`。
- 供电：储能塔能量口按 `through_ports` 取速率后调用 `Tower::step`。
