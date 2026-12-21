# tools-blueprint-projection-later 分片

空白蓝图、蓝图扫描器、投影标记、蓝图册，以及六个界面数据条目（旋转翻转、材料清单、选区保存、卸载、显隐透明度、层切换），共 10 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.records` | 蓝图记录的内容：尺寸、方块表、每格编号、可选机器配置；文本格式 |
| `fields.format_version` | 扫描器写入的格式版本，当前 1；读取时高于它的版本被拒绝 |
| `fields.saved_with_world`、`team_shared`、`view_modes` | 投影标记：随存档保存、队伍共享，三档显示 |
| `fields.capacity`、`switch_by`、`team_share_keeps_author` | 蓝图册：最多 16 张，按名称切换，队伍共享时保留原作者 |
| `fields.rotate_step_degrees`、`mirror`、`translate`、`machine_facing_follows` | 投影变换：90 度步进、左右翻转、整体平移，机器朝向同步换算 |
| `fields.columns`、`export` | 材料清单：需要 / 已放置 / 背包中有 / 仓库中有，可导出采购清单 |
| `fields.markers`、`save` | 选区：两个标记框选，带名称覆盖或另存 |
| `fields.keeps_position_record`、`reload_to_same_place` | 卸载：保留位置记录，下次加载回到同一处 |
| `fields.settings`、`local_only` | 显隐、透明度、高亮缺失三项，只存本地，不改世界 |
| `fields.modes`、`layer_keys`、`shortfall_per_block` | 层切换三档，上下键移动当前层，缺料按方块汇总 |

规则见 `mw_gear::tools_blueprint_projection_later`：`Blueprint`、`Selection`、`BlueprintBook`、`Transform`、`ViewState`、`Display`、`ProjectionSlot`、`ProjectionMarker`、`material_rows`、`purchase_list`、`shortfall`。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 登记册里蓝图层切换的档位写作 `I2`，不是数字档位，分片未写 `tier`。
- 透明度的取值范围与默认值、高亮颜色：没有给出。规则暂按 0 至 100 的百分比、默认 50 实现，仅为实现占位，待确认。
- 变换顺序（先翻转、再旋转、最后平移）与旋转方向（顺时针，从上往下看）：没有给出，规则按此实现，待确认。
- 朝向只有 4 个水平方向（北东南西）；上下朝向的机器如何换算没有给出。
- 机器配置的内容格式：没有给出，规则只存“格下标到配置文本”。
- 蓝图尺寸上限、方块表容量（规则按 16 位编号）：没有给出。
- 蓝图册满 16 张时的处理：规则拒绝新增，覆盖同名仍可。
- 采购清单如何交给配方查询：规则只输出（方块 id，缺口数量）；已放置按世界里放对的格数计。
- 队伍共享的权限、同步与署名展示：没有给出，规则只保证共享副本的作者不变。
- 接线时需要：物品与方块登记（空白蓝图、扫描器、蓝图册、投影标记）、世界与存档里的标记与投影记录、本地显示设置的持久化、界面与按键、投影渲染。
