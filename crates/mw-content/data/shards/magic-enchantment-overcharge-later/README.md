# magic-enchantment-overcharge-later 分片

工具模块伐木、护甲模块勘测、踏阶、弹跳、稳行，以及谐能多用工具三级，共 6 项，均为“提议”数值（`provisional`）。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.class` / `name` | 全部 | 登记册的类与中文名 |
| `fields.tool_shape` / `max_logs` / `extra_wear_per_block` | 伐木 | 斧专用；一次至多 32 块相连原木；每块多耗 1 点耐久 |
| `fields.slot` | 勘测、踏阶、弹跳、稳行 | 护甲部位：勘测为头盔，其余为靴子 |
| `fields.shows` / `energy` | 勘测 | 显示所视方块谐谱与所在区谐场当前值、上限；不耗能 |
| `fields.max_rise` | 踏阶 | 自动跨上的台阶高度，1 格 |
| `fields.jump_bonus_pct` / `compatible_with` | 弹跳 | 跳跃高度 +50%；可与缓冲同装 |
| `fields.ignores` | 稳行 | 不受冰面打滑与泥沼减速影响 |
| `fields.forms` / `durability` / `module_slots` | 多用工具三级 | 镐、斧、铲、锄四形态共用耐久 1,500，2 个模块位 |

规则见 `mw_gear::magic_enchantment_overcharge_later`：`fell_plan`、`fell_fits`、`survey_reading`、`step_up`、`spring_jump_mm`、`boots_compatible`、`tread_effect`、`MultiTool`。

## 待设计

- 伐木“每块多耗 1 点耐久”是否包含被点击的第一块：规则按每块都计（32 块共 32 点额外耐久），需评审确认；基础耐久照常按一次使用扣。
- 伐木的相连判定（是否含斜向、是否限同种原木、树叶是否一并处理）：未给。
- 勘测读数中谐谱的显示格式与“所在区”的判定：未给；规则只接收调用方传入的谐谱与区值。
- 踏阶对半砖、台阶方块的高度换算：未给；规则只按整格数判断。
- 弹跳跳跃高度的基础值：未给，规则用毫格作为调用方给的输入，向下取整。
- 稳行对泥沼减速的具体系数、冰面摩擦系数：不在此组，由调用方传入。
- 多用工具的配方、材料、是否可再装伐木以外的斧专用模块、形态切换冷却：均未给。
- 接线时需要：登记册 id 对应的物品与方块登记、物品附加数据键（建议 `gear.multi_tool` 存形态与磨损）、模块位界面与模型贴图、伐木与踏阶等在玩家移动与采掘事件中的调用点。
