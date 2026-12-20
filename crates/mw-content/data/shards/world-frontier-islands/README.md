# world-frontier-islands 分片

浮礁带内容 22 项：浮礁晶矿与渣矿、原矿块与材料、能量簇 3 种、汲能器 t4–t6、读数仪、手持汲能器、信标灯、锚点、短程载具、浮礁套 4 件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.theme` | 浮礁主题：晶簇、熔渣、苔原，与 `mw_ruins::Theme` 一一对应 |
| `fields.sample_capacity`、`sample_recover_per_s` | 能量簇容量 C 与每秒恢复 r。**暂定**：取设计文档验收样例（C = 1,000，r = 2），条目标 `provisional: true` |
| `fields.rate_p_settable`、`drop_to_recover_at_empty` | 汲能器速率 p 可设；储能降到 0 后输出降为 r |
| `fields.unlimited_when` | 手持汲能器在 p ≤ r 时可无限持续 |
| `fields.shows` | 读数仪显示：储能、恢复速率、预计降到恢复速率的秒数 |
| `fields.hostile_mobs`、`fall_damage` | 短程载具：往返浮礁，无敌对生物、无坠落惩罚 |
| `fields.drops`、`from`、`source`、`grows_with` | 矿物、原矿块与材料的来源关系 |
| `fields.decor`、`form`、`derived_from` | 装饰方块形态，由浮礁岩衍生 |

规则见 `mw_ruins::world_frontier_islands`：每秒 `可用 = 储能 + r`，`输出 = min(p, 可用)`，`储能 = min(C, 可用 - 输出)`。验收样例（C = 1,000、r = 2、p = 6）：第 250 秒降到 0，0 至 400 秒累计输出 1,800，第 400 秒停用后第 900 秒回满。设计文档 `docs/design/world/frontier-islands.md` 为提案状态。

## 待设计

- 各簇各自的 C 与 r：只有验收样例的一组数，真实数值没有给出，三个能量簇共用样例值并标暂定。
- 汲能器 t4、t5、t6 各档的最大速率 p 与接入电网的供电等级：没有给出。
- 手持汲能器的作用距离、可供的设备功率上限：没有给出。
- 浮礁晶、浮礁渣、原矿块的冶炼与合成配方，矿石硬度与产出数量：没有给出，本分片不含 `fields.recipes`。
- 苔原浮礁的特产矿与对应原矿块：没有给出。
- 短程载具的速度、载员与耐久：没有给出。
- 信标灯的照射范围、锚点的固定半径：没有给出。
- 设计文档待确认：储能为 0 时恢复速率是否暂时减半，当前按“不减半”实现。
