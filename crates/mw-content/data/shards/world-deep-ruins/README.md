# world-deep-ruins 分片

分层遗迹内容 16 项：遗迹储物箱、拆解台、切割工具 t1–t3、遗迹档案、残存设备 6 种、遗迹套 4 件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.content_from`、`boxes_per_layer` | 储物箱内容由种子与坐标决定，每层 0、1 两个箱，只有 0 号箱放档案 |
| `fields.refund_num/refund_den`、`unit`、`micro_per_unit` | 拆解台返还配方材料的 1/2，按微份计。1 份 = 120 微份**暂定**（取材料篇验收样例），条目标 `provisional: true` |
| `fields.no_rounding_loss` | 先累计总微份再取半，不逐件取整丢失 |
| `fields.level`、`opens_layers` | 切割工具能级，能开的封门层：能级 1 开第 2 层，能级 2 加第 3 层，能级 3 加第 4 层 |
| `fields.marks_deposits`、`marks`、`survey_level` | 档案读取后在勘测图层标出附近 3 个矿床的位置与主矿，知识等级 1 |
| `fields.damaged`、`dismantle_only`、`supplement` | 残存设备损坏、只能拆解；t1 档的三种为补充来源 |
| `fields.decor`、`form` | 装饰方块形态 |

规则见 `mw_ruins::world_deep_ruins`。封门能级、拆解返还与档案数量取自设计文档 `docs/design/world/deep-ruins.md`（提案状态）与 Issue 说明列。

## 待设计

- 各残存设备拆解后的真实材料与数量：取决于各设备的正式配方，没有给出，本分片不含 `fields.recipes`（设计文档里的“旧电机 = 2 铜线 + 1 钢 + 1 磁体”只是测试配方，未写入数据）。
- 拆解台的耗时与所需能量：没有给出。
- 切割工具的合成配方与耐久：没有给出。
- 档案“附近”的搜索半径：没有给出，规则按全部候选里取最近 3 个。
- 遗迹战利品表引用了 `base:ruin_archive_far`、`base:ruin_archive_deep` 与 `base:ore_titanium`，它们不在本分组预期清单内，需要登记册或其他分组补齐。
- 设计文档待确认：遗迹是否放怪物、返还一半是否合适、档案标 3 个矿床是否太容易。
