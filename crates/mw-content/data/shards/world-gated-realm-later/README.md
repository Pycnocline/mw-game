# world-gated-realm-later 分片

封印区后期内容 19 项：秘境展示台、解封进度碑、两个奖杯、入口激活件、秘境进度图、6 个解封纪念台、试炼纪录面板、6 个封印区特产采集物。kind 分布：item 13、block 4、trigger 2。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.holds`、`shows`、`display_only` | 展示台陈列精炼品或特产采集物，显示来源区与数量，纯展示 |
| `fields.facets`、`lights_on` | 进度碑六枚刻面，随各区解封逐面点亮 |
| `fields.on` | 奖杯触发条件：首个封印区试炼达成、六区全部解封 |
| `fields.one_shot`、`consumed_on_use`、`effect`、`energy_level` | 入口激活件一次性使用，消耗后入口永久开启，能级 3 配方 |
| `fields.zone`、`appears_on`、`inscribes`、`window_secs` | 纪念台随解封当刻出现，刻有解封时刻与 300 秒累计量 |
| `fields.best_window_total` | 试炼纪录面板显示历史最高的 300 秒窗口累计量 |
| `fields.harvested_from`、`used_by` | 特产采集物由同号封印区矿采得，供各自材料配方使用 |

规则见 `mw_gates::world_gated_realm_later`，试炼累计与解封沿用 `mw_gates::realm`、`mw_gates::world_gated_realm`。

## 待设计

- 能级 3 的激活材料配方、秘境进度图与纪念台的合成：没有给出，本分片不含 `fields.recipes`。
- 各区纪念台的外观与摆放位置：没有给出。
- 特产采集物对应的材料配方与掉落数量：没有给出，`harvested_from` 只按编号对应推出，未经说明列确认。
- 六区全部解封奖杯底座上“六个达成时刻”的排版：没有给出。
- 供奉兑换比例沿用 `world-gated-realm` 的待确认项，本组不改。
