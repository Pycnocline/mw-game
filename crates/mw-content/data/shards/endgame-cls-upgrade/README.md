# endgame-cls-upgrade 分片

恒星熔炉星痕升级树的 12 个节点，共 12 项，全部是数据（kind `data`，class `upgrade`），点数合计 35。规则见 `mw_endgame::endgame_cls_upgrade`（标识、效果、前置对照与按标识还原升级树），购买、重置与加成折算沿用 `mw_endgame::star_upgrades`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `provisional` | 说明列没有“暂定”“提议”，均为 false；前置另标 `prerequisites_provisional` |
| `fields.cost_points` | 点数，取说明列“点数 N” |
| `fields.branch` | 分支：`output`（产能）、`saving`（节约）、`core`（核心），来自设计的提议 A |
| `fields.effect` / `amount` | 效果种类与数值，取说明列：并行 +k、+1，耗量 −5%，核温 +500 度，批时长 −10%，点火费用 −50 份，里程碑阈值每 800 份，等 |
| `fields.prerequisites` | 直接前置节点（提议 A），`prerequisites_provisional` 恒为 true |
| `fields.other_requirement` | 节点以外的前置：`plasma_bay_built`（已建成等离子舱）、`branch_points_saving_3`（节约分支已分配至少 3 点） |

无 `fields.recipes`：升级节点不是配方。

## 待设计

- 前置关系与分支来自设计的提议 A，尚未拍板，所以数据里整体标记为提议；点数与效果取说明列。
- “再 −10%”按相加理解（两级共 −20%），沿用 `Perks::cycle_cut_pct` 与 `fuel_saving_pct` 的现有实现；若要按连乘（0.9 × 0.9）需维护者确认。
- “换档过渡期不额外耗燃料”：当前核心的换档（`Core::set_level`）立即生效、没有过渡期额外耗料，所以该节点暂无可观察的效果，只在 `Effect::NoTransitionFuel` 里占位。过渡期长度与额外耗量未给。
- “终局配方许可”开放哪些最终材料配方：由配方分片提供；终局合成舱（#640）读 `Tree::final_license`。
- 节点点数的获得节奏（每 1,000 份燃料一点、每 5,000 批一点）来自设计与现有实现，不在本分片。

## 接线时需要

- 数据登记与升级台界面（#641 的升级台）；节点的图标与文案。
- 存档：升级树按购买顺序存标识，读档用 `tree_from_ids` 重放（点数传足够大的值或已得点数）。
