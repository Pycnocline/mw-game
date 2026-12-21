# tools-base-turrets-later 分片

尖桩、路障、三级守卫塔（并含一、二级）、炮台改装件三种、供电扩展、护墙、目标名单、射程投影、警报器、捕兽夹，共 14 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.range_cells`、`damage`、`energy_per_shot`、`interval_ms` | 守卫塔：t1 16/6/200，t2 24/10/400，t3 32/16/800；每次射击耗电，只攻击敌对生物 |
| `fields.slot`、`rate_percent`、`range_add_cells`、`energy_percent`、`max_per_tower`、`stacks` | 改装件：射速 +25%、射程 +8 格、耗能 −25%；每座塔最多 2 件，同种不叠加 |
| `fields.extra_shots_without_power` | 供电扩展：缺电时多撑 20 次发射 |
| `fields.absorbs_attacks`、`tower_takes_damage`、`repairable` | 护墙：承受攻击、塔不受损、可修复 |
| `fields.categories`、`locked_off` | 目标名单：地表敌对、洞穴敌对、精英可勾选；玩家与中立不可勾选 |
| `fields.damage`、`root_ms`、`rearm_with` | 捕兽夹：4 点伤害，定身 3 秒（3000 毫秒），之后需扳手重新张开；玩家与中立不触发 |
| `fields.effects`、`retrieve_with` | 尖桩：伤害与减速，扳手收回；玩家与中立不触发 |
| `fields.materials`、`blocks`、`repairable` | 路障：木质或钢质，挡敌对路径，受攻击损坏，可修复 |
| `fields.range_cells`、`on_signal`、`affects_creatures` | 警报器：32 格内发声与屏幕提示，不影响生物 |
| `provisional` | 二级守卫塔的射击间隔未写明，沿用一级的每秒 1 次，标暂定 |

规则见 `mw_combat::tools_base_turrets_later`（`Tower`、`TowerTier`、`Upgrade`、`TargetList`、`SnareTrap`、`SpikeStake`、`Durable`、`wall_absorb`、`Siren`）。

## 待设计 / 接线

- 所有条目的配方、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 二、三级塔的射击间隔：只有一级写明每秒 1 次，规则沿用 1000 毫秒（二级标暂定，三级同样需确认）。射速件按 1000×100÷125 取 800 毫秒。
- 节能件的取整：800 能量降 25% 为 600，规则向下取整（暂定）。
- 供电扩展：缓冲何时补满没有给出，规则取“装上即满，储能够一发时补满”（暂定）；缓冲发射不耗能量。
- 尖桩的伤害值与减速幅度（“少量”）：没有给出，规则由调用方传入，数据里不含数值。
- 路障与护墙的耐久、木质与钢质的差异、修复所需材料与速度：没有给出，`Durable` 由调用方传入上限。路障是否也挡中立生物没有给出，规则只挡敌对。护墙倒下后塔是否受损没有给出，规则取倒下后才传到塔（暂定）。
- 精英属于独立类别，勾选“精英”关闭时不再把精英当作地表或洞穴敌对（暂定）。
- 警报器的声音、屏幕提示的样式与持续时间：没有给出，规则只返回范围内应提示的玩家编号。
- 接线时需要：方块与物品登记、世界里生物分类与位置快照、伤害与定身结算、扳手交互、目标名单界面、射程投影绘制、`mw-play` 存档。
