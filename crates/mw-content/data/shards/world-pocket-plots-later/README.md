# world-pocket-plots-later 分片

试验地块后期内容 12 项：天空与天气面板、中心标记、地层编辑台与预设台、空域开关、门重连器、四种地层预设、重置开关。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.options`、`changes_rules`、`outside_plot` | 天空三选（昼空、昏空、星空）只改观感；天气三选（晴、雨、雪）不影响地块外 |
| `fields.position`、`purpose` | 中心标记放在地块中心，用于对齐蓝图朝向与原点 |
| `fields.max_layers`、`allowed`、`saves_as` | 地层编辑台最多 8 层，只许已登记的四种地层材质，可存为预设 |
| `fields.stores`、`exports_with_blueprint` | 预设台保存整套地层与环境，可随蓝图导出 |
| `fields.mode`、`keeps` | 空域开关：无地表，只留边界 |
| `fields.relinks_to`、`keeps_contents` | 重连器把拆除后的地块门连回原地块，内容不丢 |
| `fields.material`、`choose_on` | 四种平地层材质，首次进入时选择 |
| `fields.clears`、`then`、`keeps` | 重置开关清空设备并重选地层，不影响主世界与蓝图 |

规则见 `mw_ruins::world_pocket_plots_later`，地块尺寸沿用 `world_pocket_plots::PLOT_SIZE`。

## 待设计

- 星光亮度的档数与取值范围：没有给出，规则未建模。
- 单层最大厚度与总厚度上限：说明列只给层数上限 8；本实现按“每层至少 1 格、总厚度不超地块边长 64”校验，待确认。
- 预设的存储格式与蓝图导出的容器：本实现提供文本编码，正式格式待定。
- 中心标记的高度与朝向：没有给出，只算水平位置。
- 重连器的合成、使用次数：没有给出。
