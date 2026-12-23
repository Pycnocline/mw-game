# tools-blueprint-later 分片

空白蓝图、蓝图扫描器、蓝图册，以及三个界面数据条目（旋转翻转、材料清单、选区保存），共 6 个 id。蓝图直接建成实物，不做半透明投影，见[决策 0012](../../../../../docs/decisions/0012-no-projection.md)。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.records` | 蓝图记录的内容：尺寸、方块表、每格编号、可选机器配置；文本格式 |
| `fields.format_version` | 扫描器写入的格式版本，当前 1；读取时高于它的版本被拒绝 |
| `fields.capacity`、`switch_by`、`team_share_keeps_author` | 蓝图册：最多 16 张，按名称切换，队伍共享时保留原作者 |
| `fields.rotate_step_degrees`、`mirror`、`translate`、`machine_facing_follows` | 蓝图变换：90 度步进、左右翻转、整体平移，机器朝向同步换算 |
| `fields.columns`、`export` | 材料清单：需要 / 已放置 / 背包中有 / 仓库中有，可导出采购清单 |
| `fields.markers`、`save` | 选区：两个标记框选，带名称覆盖或另存 |

规则见 `mw_gear::tools_blueprint_later`：`Blueprint`、`Selection`、`BlueprintBook`、`Transform`、`material_rows`、`purchase_list`、`shortfall`。游戏里的框选复制与粘贴（`mw-play` 的 `build_tool`）用的就是这套格式。

## 待设计 / 接线

- 所有条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 变换顺序（先翻转、再旋转、最后平移）与旋转方向（顺时针，从上往下看）：没有给出，规则按此实现，待确认。
- 朝向只有 4 个水平方向（北东南西）；上下朝向的机器如何换算没有给出。
- 机器配置的内容格式：没有给出，规则只存“格下标到配置文本”。
- 蓝图尺寸上限、方块表容量（规则按 16 位编号）：没有给出。
- 蓝图册满 16 张时的处理：规则拒绝新增，覆盖同名仍可。
- 采购清单如何交给配方查询：规则只输出（方块 id，缺口数量）；已放置按世界里放对的格数计。
- 队伍共享的权限、同步与署名展示：没有给出，规则只保证共享副本的作者不变。
- 接线时需要：物品登记（空白蓝图、扫描器、蓝图册）和蓝图册界面。
