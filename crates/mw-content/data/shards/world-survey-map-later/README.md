# world-survey-map-later 分片

勘测图后期 11 项：探岩杆、勘测路标、图层筛选面板、采空标记、图层清除开关、首台矿根钻机奖杯、五种外域露头。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.range`、`detects` | 探岩杆：点击方向 3 格内提示水、空洞、矿体；只读，不写知识等级 |
| `fields.toggle_on_click`、`merges_with_layer` | 勘测路标：再次点击切换显示，随图层合并，不改知识等级 |
| `fields.multi_select`、`stored` | 筛选面板：可多选，其余淡化，只存在本机界面 |
| `fields.auto_when_remaining`、`manual_cancel` | 采空标记：剩余读到 0 自动标记，可手动取消 |
| `fields.needs_confirm`、`team_merged_unaffected` | 图层清除：二次确认，队伍已合并部分不受影响并提示 |
| `fields.run_ms` | 首台矿根钻机奖杯：连续运转 600,000 毫秒（10 分钟） |
| `tier`（露头） | 暂定：钛 1、钨 2、铱 3、礁晶与礁渣 4，标 `provisional` |

规则见 `mw_survey::world_survey_map_later`。

## 待设计

- 外域露头的具体档位对应：说明只写“档位 1 至 4”，本分片的映射是暂定。
- 露头对应的外域特产矿床类型与外观：没有给出。
- 探岩杆的耐久与合成：没有给出。
- 采空标记取消后，再次采空是否重新自动标记：规则里取“读数回升后重置取消记录”，待确认。
