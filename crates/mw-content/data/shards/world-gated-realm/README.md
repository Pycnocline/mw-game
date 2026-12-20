# world-gated-realm 分片

封印区内容 44 项：6 种封印区矿、试炼台、供奉台、原矿块、特产精炼品、封印区材料各 6 个，另有试炼台输入口、进度面板、入口信标、封印标记、秘境套 4 件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.zone` | 封印区编号 1 至 6，同一编号的矿、试炼台、供奉台、原矿块、精炼品、材料互相对应 |
| `fields.window_secs`、`window` | 试炼窗口 300 秒，区间 (t − 300, t]，达标当刻解封 |
| `fields.need`、`trial_item` | 第 1 区规定数量 60、物品为钢板。**暂定**：取设计文档验收样例，条目标 `provisional: true` |
| `fields.unseal_on_reaching_need`、`items_consumed`、`becomes` | 达标即解封；交付物被消耗；解封后试炼台转为同号供奉台 |
| `fields.exchange_need_for_one` | 供奉兑换：交付 1 份“规定数量”换 1 份精炼品。**暂定**：设计文档把兑换比例列为待确认，条目标 `provisional: true` |
| `fields.specialty`、`drops`、`root_drill_sustained`、`minable_after_unseal` | 矿与特产对应；解封后可开采，矿根钻机可持续采 |
| `fields.inputs` | 输入口接受物流送入与手工放入 |
| `fields.shows`、`lists` | 面板显示窗口内累计与还差多少；信标列出已解封区数量 |
| `fields.at`、`damage` | 封印标记在未解封区边缘提示，不造成伤害 |
| `fields.available_outside` | 封印区材料外面没有 |

规则见 `mw_gates::world_gated_realm`，试炼累计与解封沿用 `mw_gates::realm`。设计文档 `docs/design/world/gated-realm.md` 为提案状态。

## 待设计

- 第 2 至 6 区的规定数量与试炼物品：说明列只说“规定数量”，设计文档只给了第 1 区钢板 60 的样例。代码 `realm::ZONES` 里有 40、30、20、12、8，但没有设计出处，未写入数据。
- 供奉兑换比例：`realm::offering_yield` 与 `TrialState::refined` 现按“2 倍规定数量换 1 份”计算，说明列写的是“交付规定数量换一份”。本组 `exchange_refined` 按说明列实现（1 倍），两者不一致，需要维护者确认后统一。
- 矿根钻机对封印区矿的产率、矿的硬度与矿床大小：没有给出。
- 六种封印区材料与精炼品的名称、加工配方：没有给出，本分片不含 `fields.recipes`。
- 入口信标的激活材料（设计文档只写“能级 3 的材料”）与外观：没有给出。
- 封印标记的作用距离、提示文字：没有给出。
- 秘境套 4 件的外观与发光：没有给出。
