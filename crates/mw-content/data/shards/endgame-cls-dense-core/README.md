# endgame-cls-dense-core 分片

13 种致密核，分属 6 个材料族（基础金属 6、稀有金属 1、晶体 2、矿物 2、聚合物 1、能源物质 1）。规则见 `mw_endgame::endgame_cls_dense_core`，压缩与轮转吸收复用 `mw_endgame::archive::Compressor`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 无档位，不写 |
| `provisional` | 全部为 true：登记册写明“目标数量是占位值” |
| `fields.class` | 均为 `dense_core` |
| `fields.family` / `family_id` | 材料族名与编号（1 基础金属、2 稀有金属、3 晶体、4 矿物、5 聚合物、6 能源物质），编号即 `archive::Atlas` 的族编号 |
| `fields.material` | 被压缩的材料名（不是登记 id，见待设计） |
| `fields.target` | 说明列给出的目标份数：基础金属与煤 10,000，金 2,000，石英、红晶、玄武岩粉、硫、树脂 5,000 |
| `fields.target_proposed` | 提议 B 的修订目标（已确认取舍 35 采纳）：铁 20,000、铜 15,000、镍 8,000、红晶 3,000、玄武岩粉 20,000、煤 20,000，其余不变，合计 133,000 |
| `fields.recipes` | 压缩配方：`inputs` 为 `[材料名, 份数]`，`unit: share` 即份；`ms` 为单种材料独占压缩机时的最短毫秒（每份 10 毫秒），`rate_per_s` 为每台压缩机每秒吸收上限 100 |

## 待设计

- 目标数量用哪一列：说明列与终局 05 样例用 `target`；已确认取舍 35 采纳了 `target_proposed`。两列都写进数据，接线时由维护者定用哪列，模块只接收调用方给的目标数。
- 压缩机吸收的物品 id 与形态（粉、锭还是碎粉）：说明列只写“材料”，`material` 只记材料名，输入物品的具体 id 未给，接线时按材料表确认；玄武岩粉按“粉”记为 `basalt_dust`。
- 解封返还比例 50% 出自提议（解封器 `base:dense_core_unsealer` 本身不在本组）；`unseal_refund` 按目标数量向下取整。
- 致密核不进普通库存分类，改按图鉴显示，具体存放（致密核架 `base:dense_core_shelf`）不在本组。
- 档位：登记册为“—”，不写 `tier`。

## 接线时需要的东西

- 物品登记：13 个 id，不进普通库存分类。
- 压缩机：用 `endgame_cls_dense_core::materials(&[(材料键, 目标, 族)])` 装配 `Compressor`，顺序即轮转顺序；产出的 `CoreMade` 记入 `archive::Atlas`（族计数，用于原初合金检查）与 `Collection`（按颗点亮）。
- 图鉴终端、任务“点亮一个整族”与奖杯“图鉴全亮”读 `Collection::family_complete`、`all_lit`；族印章在 `complete_families` 变化时发放。
- 材料键与致密核键由物品表分配，本模块不规定数值。
