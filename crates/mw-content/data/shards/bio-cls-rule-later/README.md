# bio-cls-rule-later 分片

农业与生物类 later 阶段的饮食规则数据项，共 6 项（种类 data，类 rule，无档位）。规则在 `crates/mw-crops/src/bio_cls_rule_later.rs`，玩法测试在 `crates/mw-crops/tests/bio_cls_rule_later.rs`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 均为 `rule` |
| `rule_meal_class.classes` | 份量四档：小食 ≤2、轻食 3–5、正餐 6–9、大餐 ≥10，附进食时长（毫秒 800、1200、1600、2400）；`strict_uses_base_satiety` 表示严格预设仍按折算前的饱足值分档 |
| `rule_hunger_status` | `presets` 适用的预设（标准、严格）；`steps_percent` 与 `labels` 五档；`display` 只在状态栏显示文字；`penalty` 恒为假 |
| `rule_food_tooltip` | `shows` 悬浮说明三项；`window` 最近进食次数 12；`never_eaten_text` 从未吃过的文字；`same_source_as` 与食谱图鉴同源 |
| `rule_nutrient_panel` | 按键打开；四类营养当前值、阈值 50 的标记、每类最近一次补充来源；`read_only` 真，`command_entry` 假 |
| `rule_recipe_sort` | 灶台菜谱视图的四个排序键、材料够/不够两种筛选，“已做过”标记取自食谱图鉴 |
| `atlas_cuisine` | 队伍首次做出某道菜时登记；与最近 12 次进食无关，只给收集进度与“已做过”标记 |

`provisional: true`（说明列写“提议”）：`rule_meal_class`、`rule_nutrient_panel`、`atlas_cuisine`。

## 规则里的取舍

- 饱足提示：取当前占上限比例不超过的最大档位，即 ≥100% 饱、≥75% 微饿、≥50% 饿、≥25% 很饿、其余为空；轻松预设不启用饱腹，不显示。
- 食物提示：“从未吃过”指食谱账里没有进食记录；以前吃过但已不在最近 12 次内的，显示吃过 0 次。
- 菜谱排序：升序，同键按名称；名称按字符串编码顺序。

## 待设计

- 饱足值上限的具体数值、面板的打开键位与布局、状态栏位置：未给。
- 排序的升降序切换、名称排序的语言规则：未给。
- 食谱图鉴的菜品总数来源与收集奖励：未给，只做进度与标记。
- 营养面板“补充来源”的保存期限：未给。
- 界面、存档与 `mw-play` 接线由我方负责。
