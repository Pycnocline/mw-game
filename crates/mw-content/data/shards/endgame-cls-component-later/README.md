# endgame-cls-component-later 分片

物料胶囊三档、星痕结晶、解析炉并行单元、星核燃料原料、真空玻璃板、样本盒，共 8 项（展开 8 个 id）。阶段为首版之后（later）。规则见 `mw_endgame::endgame_cls_component_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位；样本盒无档位，不写 |
| `provisional` | 胶囊、星痕结晶、并行单元三类为 true（说明列写“提议”），其余为 false |
| `fields.class` | 均为 `component` |
| `fields.max_kinds` / `max_total` / `solids_only` / `view_contents` | 胶囊至多 32 种，总量 4,096、16,384、65,536 件，只装固体，按住查看清单 |
| `fields.from_points` / `to_crystals` / `irreversible` / `confirm_required` | 1 点星痕兑换 1 枚结晶，不可逆，兑换前二次确认 |
| `fields.requires_node` | 兑换需要“星痕外送”节点（提议节点，当前星痕升级树尚无此节点） |
| `fields.spent_by` | 原初稳定芯与原初汇聚芯各另耗结晶 2 枚 |
| `fields.max_units` / `extra_samples` / `extra_power_rings` | 并行单元至多 4 个，每个使同时处理的样本数 +1，功率按压缩环加 1 级计 |
| `fields.removable_while_working` / `returns_to_inventory` | 炉工作中不可取回，取回后回物品栏 |
| `fields.compartment` / `mix_regions` | 样本盒按区域分格，不同区域不混放 |

## 待设计

- 胶囊的合成配方、打包器与拆包器（`base:bulk_packer`、`base:bulk_unpacker`，不在本组）；“按种类顺序”释放的顺序规则只在拆包器里用，本组按装入顺序保存清单。
- 胶囊装入超过总量时代码只装下能装的部分、返回实际件数；是否应整件拒绝：说明列未写。
- 星痕结晶的合成与兑换界面、兑换所扣的是“已得点数”还是“未分配点数”：未给，代码接收调用方给出的可用点数。星痕外送节点（`base:star_forge_up_shard_export`，3 点，前置三环许可）尚未进入升级树枚举，需要后续合入。
- 并行单元：加装对产出的影响。说明列只写“同时处理的样本数 +1、功率 +1”；产出按压缩环级别缩放的规则在 `resolver::Resolver` 内，本组只给样本数、功率与每批耗能，不改解析炉，产出缩放待接线时定。
- 样本盒的容量、格数、物品栏占位：未给。星核燃料原料与真空玻璃板的配方：未给（燃料合成配方在 #598 分片）。
- 真空玻璃板的含量取材料表的板（120 微份）；其他形态未登记。

## 接线时需要的东西

- 物品登记：8 个 id；胶囊需要可携带清单的物品内容载体（`Capsule` 的清单），存档由接线层负责。
- 兑换入口调用 `Crystals::exchange(licensed, confirmed, &mut points, n)`，其中 `confirmed` 是控制台二次确认。
- 解析炉并行：功率面板用 `Parallel::power_per_s`，取回按钮用 `Parallel::remove(&resolver)`。
- 样本盒：`SampleCase::add/take`，区域编号由区域资源表提供。
