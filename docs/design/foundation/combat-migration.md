# 战斗包迁入 mw-mod-combat 的扩版方案

**状态**　已实现。依据 [simulation-hosts.md](simulation-hosts.md) 第 2.3 节。`mw-mod-combat` 扩至 v2，单机包 `client/play/src/packs/combat*.rs` 只留世界侧接线，旧读器在 `combat_save.rs`。

## 目标

把单机包 `client/play/src/packs/combat*.rs` 的战斗状态迁入 `mw-mod-combat`（域 `base:combat`）。玩家看到的行为不变，旧 `combat_state` v1 存档无损导入。迁后每侧只留一个写编码器和必要的旧读器。

## 逐项核对

| 字段 | 旧 `combat_state` v1 | 现 `base:combat` v1 | 结论 |
| --- | --- | --- | --- |
| 生物编号 | 键为生物 `actors` 域的编号 | `enemies` 键为实体编号 | 同一编号空间，一一对应 |
| 生物种类 | 不存，由 `actors` 记录给出，只有 `base:mob_wanderer` | `kind` 须出现在 `MOBS_JSON` | `base:mob_wanderer` 在表中，唯一 |
| 位置 | 不存，位姿在 `actors`（毫米） | `pos` 为整格 | 导入时取 `actors` 位姿向下取整。位姿仍由生物包持有，战斗域只缓存整格 |
| 生命、上限、再生 | `hp`、`max_hp`、`regen_per_s` | `Fighter` 同三项 | 一致。现 v1 要求再生等于词缀再生，旧档由同一规则库算出，导入时核对，不符则拒绝 |
| 精英词缀 | 词缀编码 0–5 | `Elite::encode` | 导入时按词缀名映射，编码须逐项对照 `mw-combat` 枚举，缺项即停 |
| 战斗计时 | 每只 `last_attack_ms`；全局 `spawn_counter`、`last_spawn_ms` | 只有 `due_ms` 与 `kills` | **缺字段，须扩版** |
| 刷怪骰 | `judge(seed,[序号,1..4])` | `spawn` 用 `judge(seed,[编号,0..3])` | 同一世界会刷出不同精英，**须保留旧骰序** |
| 再生时机 | 仅在被攻击结算时 `second(伤害)` | 每整秒 `second(0)` | 精英再生速度会变。**须显式取舍**，见待定项 |
| 炮塔、击倒数 | 无 | `towers`、`kills` | 旧档导入为空与 0 |

## 扩版：`base:combat` v2

1. 每只敌人增加 `last_attack_ms`；全局增加 `spawn_counter`、`last_spawn_ms`。其余字段不动。
2. 新命令 `spawn_at 编号 生物名 x y z 序号`：骰序按旧 `[序号, 1..4]`，生命用旧基础值 10。旧命令 `spawn` 保留。
3. 新命令 `attacked id 时刻`：记录 `last_attack_ms`，供宿主按冷却判断。
4. 版本由 `restore` 的 `version` 参数区分：v1 补 0 读入，只写 v2。

`base:combat` 现 v1 是否已有真实存档由发布侧确认。若没有，v1 读器只用于测试。

## 宿主与模块的分工

- 刷怪地点、光照、追击移动、对玩家伤害、掉落物依赖世界坐标与玩家位置，留在单机宿主的薄适配层。模块只持有战斗状态并经命令修改。
- 单机宿主通过本地模拟安装 `CombatModule`。`combat_state` 域只读一次导入，之后写 `base:combat`，不再写旧域。
- 导入以生物编号与 `actors` 求交：只在 `actors` 的敌怪记录取并集的一侧做补缺。有战斗记录而无生物，丢弃（旧包本就如此清理）；有生物而无记录，按默认状态补。两侧同编号但种类不是 `base:mob_wanderer` 时停止导入并报错。

## 迁移步骤

1. 扩版 `mw-mod-combat` 并补测试：v1→v2 读入、骰序对照旧实现的固定样例、保存再读摘要一致。
2. 单机宿主装入模块，旧包改为适配层，旧读器放在单独文件，只读不写。
3. 删除旧写编码器。对旧档做导入、保存、再读的往返测试。

## 待定项

- 再生时机（已定）：保持旧行为。模块加开关 `mode regen_on_hit 1`，单机宿主默认打开，不开时仍每整秒结算。
- 实现与方案的差异：新增 `despawn`、`spawn_state` 两条命令。旧档导入遇到种类不是敌怪或再生与词缀不符的记录时，跳过该条并写日志，而不是整体停止，因为其余记录互不影响。
- 与农耕、畜牧同批改 `Cargo.toml`、`wiring_rules.py` 时会有相邻行冲突，两边都保留即可。
