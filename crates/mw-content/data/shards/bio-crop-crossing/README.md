# bio-crop-crossing 分片

十三种作物与种子、作物架（单、双）、农田、照料器、堆肥桶、肥料、种植箱，共 33 项。规则见 `mw_crops::bio_crop_crossing`，生长、杂交、性状见 `mw_crops` 已有的 `Plot`、`try_cross`、`Traits`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类别：`crop`、`seed`、`machine`、`supply`、`decor` |
| `fields.role` | 条目作用：`crop`、`seed`、`stick`、`farmland`、`tender`、`composter`、`supply`、`decor` |
| `fields.window` | 作物气候窗口：`temp` 0 寒、1 凉、2 温、3 暖、4 炽；`humid` 0 干、1 常、2 湿；`*_tol` 为容差 |
| `fields.stages`、`stage_ms` | 阶段数与基础阶段时长（毫秒，长势 0、节奏 100%） |
| `fields.rate_milli` | 基础产量，千分件每次收获 |
| `fields.produce` | 收获物标识 |
| `fields.crop`、`trait_max`、`traits` | 种子对应作物；袋上直接显示的三项性状及上限 15 |
| `fields.cross_check_ms`、`min_mature_neighbors` | 双架的杂交检查间隔与最少成熟邻居 |
| `fields.nutrient_cap`、`water_radius` | 农田养分上限与水源半径 |
| `fields.radius`、`refill_below_nutrient`、`refill_quarters`、`power_per_s` | 照料器半径、补肥阈值、每次补肥份数（1/4 份）、耗电 |
| `fields.quarter_nutrient` | 1/4 份肥料加的养分点数 |

`provisional: true` 的条目：十三个作物（登记册标“暂定”）。

## 待设计

- 作物配方（`fields.recipes`）：登记册未给任何作物架、照料器、肥料、种植箱的合成配方，没有编造。
- 堆肥桶：登记册只写“把生物质转成肥料”，没有比例、时长、容量，规则未提供。
- 肥料的工业路线产出：未给。
- 农田“水平 4 格内、高差 1 格内”按设计文档与现有 `WATER_RADIUS` 取立方范围；照料器“半径 4 格”取立方范围，登记册未说明形状。
- 双架杂交的概率、亲本选择、性状漂移沿用 `mw_crops` 已有 `cross_chance`、`try_cross`，本分片不重复数值。
- 作物突变表（品种杂交出新品种的行与概率）：未给。
- 种子的获得途径（野生种子、作物收获回种等）：登记册未给。
