# endgame-cls-reward-later 分片

终局手册、五个挑战奖杯、六个材料族印章，共 12 项，全部是物品（class `reward`）。规则见 `mw_endgame::endgame_cls_reward_later`。本组说明列没有“暂定”“提议”，`provisional` 全为 false。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.pages` | 手册的页：结构图、预览计算器、停机原因表；随研究逐页解锁 |
| `fields.calculator_inputs` / `calculator_outputs` | 计算器输入（燃烧档、环级）与输出（功率、时长、耗量） |
| `fields.stat_bonus` | 奖杯不提供属性，恒为 false |
| `fields.trigger` | 挑战或印章的触发条件（英文键） |
| `fields.max_burn_level` / `ingots` | 低档冶炼：全程燃烧档不超过 2，完成 1 块星熔合金锭 |
| `fields.streak_batches` | 连续批数：零新增催化液 20，稳定解析 10 |
| `fields.cores` | 图鉴全亮的致密核颗数：13 |
| `fields.layers` | 塔满的层数：8 |
| `fields.family` / `family_index` | 印章对应的材料族键与 `FAMILIES` 下标 |
| `fields.commemorative` | 印章是纪念物 |

无 `fields.recipes`：说明列没有给出任何配方。

## 待设计

- 手册每页对应的研究项标识、各页解锁顺序：说明列只写“随研究逐页解锁”，数据里 `research_ids` 为 `pending`。
- “可投影结构图”的内容由蓝图（#638）提供，手册只记录这一页是否解锁。
- 星熔合金锭的物品标识、配方：未给，`LowBurn::ingot_made` 由调用方在出锭时触发。
- “调配新催化液”由催化液调配器（#641）产生；`zero_waste_batch` 的 `brewed_new` 由调用方传入。
- “停机”的口径：`steady_resolve` 把任何缺口或断电视为停机，由调用方传入；若口径要排除断电，需维护者确认。
- 各族由哪几种致密核组成：只有 `docs/design/endgame/content.md` 的“提议 B”给了 13 种材料与六族分组，尚未拍板；本分片不写成员，`Lit::new` 由调用方传入材料表。族号约定为 `FAMILIES` 下标。
- 奖杯与印章的授予时机、是否可重复挑战：未给。

## 接线时需要

- 物品登记与贴图。
- 玩家存档里保存 `Manual`、各挑战的 `Streak`/`LowBurn` 与 `Lit`（印章已发放集）。
- 向 `Lit::observe` 喂 `Compressor::advance` 返回的 `CoreMade`，向连续计数函数喂解析炉与催化熔炉的批事件。
