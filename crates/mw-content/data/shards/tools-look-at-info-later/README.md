# tools-look-at-info-later 分片

准星信息与图鉴后期组的 8 个条目：7 个数据条目（`kind: data`）与 1 个物品（`base:holo_glasses`）。
规则见 `mw_items::tools_look_at_info_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`data`、`economy`、`claims`、`item` |
| `tier` | 物品档位；数据条目为 `null`；全息镜为 3（登记册 t3） |
| `fields.page`、`columns`、`conditions`、`unlock` | 掉落页：列为物品、千分概率、限定条件；条件为无限定、某地区、仅夜晚；首次击败后解锁 |
| `fields.records`、`detail`、`grants_stats`、`sorted_by` | 图鉴：记录已遇见与已击败；详情含变种、词条、掉落；不发属性；按生物标识排序 |
| `fields.shows`、`results` | 准星信息显示项；挖掘需求的四种判定结果 |
| `fields.unit` | 机器状态进度与能量的单位：千分数 |
| `fields.mature_remaining` | 成熟后剩余刻数为 0 |
| `fields.targets`、`access` | 所有者与锁：适用于容器与门；权限分无主、所有者、成员、访客、拒绝 |
| `fields.draggable`、`scalable`、`storage`、`scale_unit` | 准星信息框可拖动、可缩放，只存本地，缩放按百分数 |
| `fields.worn`、`read_only`、`opens_container`、`locked_shows` | 全息镜：戴上生效；只读不开箱；对上锁容器只显示物品种类 |

没有 `provisional` 条目：说明列没有写“暂定”或“提议”。全部条目无配方（登记册没有给出配方）。

## 待设计

- 掉落概率：登记册没有数值，规则以千分数由调用方传入；“限定条件”只有地区与夜晚两类。
- 图鉴“变种”“词条”的清单：登记册没有给出，由调用方在遇见时传入。
- 挖掘需求的档位比较：规则按“手持档位大于等于需求档位”合格，请确认。
- 机器面的数量与朝向编号：由调用方提供。
- 成长：阶段数与每阶段刻数由调用方提供（取自作物数据）。
- 所有者与锁：成员的授权来源、各权限能做的具体操作登记册没写；“访客”按“未上锁时可使用、不可管理”理解，请确认。
- 准星信息框的缩放范围与初始位置：登记册没有数值，由调用方传入。
- 全息镜：配方、视距、显示的排版没有给出，本分片不含配方；“补充”条目待确认。
