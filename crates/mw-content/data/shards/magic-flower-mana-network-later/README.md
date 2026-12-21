# magic-flower-mana-network-later 分片

腐料炉、落叶炉、元胞阵核、活格、光束探测器、远射透镜、光束泄放口、光束转台，共 8 项，均为“提议”数值（`provisional`）。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.class` / `name` | 全部 | 登记册的类与中文名 |
| `fields.energy_per_item` / `max_items_per_s` / `fuel` | 腐料炉、落叶炉 | 每件能量（15 / 6）、每秒至多件数（1 / 2）、燃料（有机废料 / 树叶、树苗、枯草） |
| `fields.contends_with` / `spacing_rule` | 腐料炉、落叶炉 | 腐料炉与反应釜争用废料；间距规则同灰渣炉（具体数值见待设计） |
| `fields.plane` / `rule` / `mature_generations` / `energy_per_cell_per_generation` / `max_per_zone` | 元胞阵核 | 13×13 平面按邻居数规则演化；存活满 5 代的活格每代产 4 能量；每区至多 1 台 |
| `fields.placed_by` / `dies_removed` / `random` / `belongs_to` | 活格 | 玩家手摆初始图形，死亡的格自动移除，无随机 |
| `fields.attaches_to` / `signal_max` / `reads` | 光束探测器 | 贴在光束中继旁，输出线路当前传输量的 0-15 信号 |
| `fields.installs_in` / `segment_max_len` / `loss_den` / `replaces` | 远射透镜 | 每段最长 24 格、损耗 1/10，替换 12 格、1/20 |
| `fields.absorbs_surplus_at_line_end` / `effect` | 泄放口 | 吞掉线路末端多余的能量，无其他效果 |
| `fields.degrees_per_pulse` / `steps_per_turn` / `carries` | 转台 | 每个信号脉冲转 22.5 度，十六步一圈 |

规则见 `mw_magic::magic_flower_mana_network_later`：`ItemBurner`、`contend`、`Lattice`、`can_place_lattice`、`BeamSpec` 与 `BeamSegment`、`detector_signal`、`sink_absorb`、`Turntable`。

## 待设计

- 元胞阵“按邻居数规则”的具体出生与存活邻居数：未给；规则由 `Lattice::new(birth, survive)` 调用方传入，测试只用经典的 3 出生、2 或 3 存活作演示，不代表最终设计。
- 元胞阵每代的时间间隔、边界是否环绕（规则按边界外视为死格）、“满 5 代”是否含初始摆放那一代（规则按摆放为第 1 代）：未给。
- “间距规则同灰渣炉”：灰渣炉的间距数值不在本分组也未在主线登记，规则没有实现间距检查，接线时按灰渣炉的间距判断。
- 腐料炉与反应釜争用废料的优先级：未给；`contend` 先各取一半库存以内的需求，余量给先到者，由调用方决定先后。
- 光束中继、分流镜本体不在主线（对应分片尚未合入），本分组的 `BeamSegment` 只实现远射透镜说明列给出的“每段最长格数 + 损耗分数 + 余数留存”，接线时应与光束中继本体合并。
- 光束探测器“当前传输量”对应的线路上限：未给；规则取调用方传入的上限，按 0-15 向下取整。
- 转台“所载中继”的方向表示与存档：未给；规则只给 16 步计数和 0.1 度单位的朝向。
- 各条目的配方、材料、耗时、研究项归属（研究项“元胞发电”在 magic-essence-research-later 里列了解锁名）：本分组没有给配方，未编造。
- 接线时需要：物品与方块登记、废料与树叶、树苗、枯草的物品分类标签、发电机并网（腐料炉与落叶炉按 `ItemBurner::step` 返回的能量接入电网）、活格的方块状态与初始图形编辑界面、光束线路的查询入口与存档。
