# power-misc-later 分片

杂项电力后期内容 28 项：熔盐三种流体与燃料盐处理机、气体与半流体发电机、燃烧室内衬与助燃口、生物质浆、过热蒸汽与过热器、叶轮座与自动供给口与拆装器、风机塔架、气象传感器、地热热源区、水库取水口与坝体、超大抽水与水轮机组、日照锅炉、四五级光伏板、失效芯块，以及冷却塔、绝缘子、光伏支架三件装饰。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`machine`、`structure`、`fluid`、`supply`、`tool`、`decor` |
| `fields.output_cap_units_per_s` / `fields.efficiency_permille` | 发电机输出上限与效率（千分比） |
| `fields.peak_units_per_s` / `fields.upgrade_multiple` | 光伏板峰值与升级倍数（每级低一级的 4 倍） |
| `fields.recipes` | 光伏板合成：4 块低一级板加对应控制板；格式同其他分片（`[id, 个数]` 对）；`ms`、`machine` 为 `null` 表示耗时与所需机器未给出 |
| `fields.port_cap_units_per_s` / `fields.efficiency_pct` | 超大机组能量口上限与效率 |
| `fields.normal_steam_per_ml` | 过热蒸汽每毫升顶普通蒸汽毫升数 |
| `fields.output_bonus_pct` | 助燃口使输出增加的百分比 |
| `fields.units_per_ml` / `fields.heat` / `fields.steam_ml_per_s` / `fields.split_permille` / `fields.threshold` / `fields.extra_fuel_heat` / `fields.oxygen_per_ml_fuel` | 说明列写“待定”或没给出的数值，填 `null` |
| 其余布尔与说明字段 | 条目说明列里的功能陈述，例如 `swap_takes_effect_same_instant`、`can_vent`、`craftable` |

规则见 `mw_power::power_misc_later`（拆成发电、水电、机组部件三个子文件）。`provisional` 条目：`fuel_salt`（每毫升发电值待定）、`chamber_oxidizer_port_t3`（耗氧量待定）、`biomass_slurry`（热值待定）、`steam_superheater_t3`（额外燃料热待定）、`steam_superheated`（是否纳入待拍板）、`solar_boiler_t0`（产汽量待定）。

## 待设计

- 燃料盐处理机：废盐分成燃料盐与增殖盐的比例、耗时与能耗未给出，规则里比例以参数传入，只保证不凭空造出物质；说明提到的“14 节新循环”没有随 Issue 给出。
- 气体发电机二级的效率未给出，`GenSpec::output` 对它返回 `None`，只确定上限 90。
- 生物质浆热值、燃料盐每毫升发电值、日照锅炉产汽量与水垢降产曲线、过热器额外燃料热、助燃口每毫升燃料的耗氧量、失效芯块的强度阈值：均未给出。
- 生物质浆归属需与农业类确认；过热蒸汽是否纳入待维护者拍板。
- 风机塔架段“提高高度项”的高度换算：只实现“每段抬高 1 格”，高度项如何进入风力发电公式属风力规则，未给出。
- 超大机组往返效率只按 87% 与 93% 逐段取整串联，水位与高差如何换算储能量见抽水蓄能分组。
- 叶轮寿命、自动供给口取叶轮的吞吐与接口位置：寿命见大型汽轮机分组，供给吞吐未给出。
- 全部条目（除两种光伏板外）的配方：Issue 未给出，没有 `fields.recipes`。

## 接线时需要的东西

- 方块、物品、流体登记与贴图模型；装饰块只需登记。
- 地热热源区需要世界生成放置与选址判定（`geothermal_well_site_ok`）；风机塔架需接风力发电的高度项。
- 叶轮座与供给口需接物流接口（从相邻容器取叶轮）、汽轮机的叶轮状态存档（`RotorMount` 尚无存档编码）。
- 燃料发电机、光伏板需要接入电网的电源登记；半流体发电机需要接 `base:biomass_slurry` 流体口。
- 熔盐三种流体、处理机、过热器、助燃口都需要流体口接线；过热蒸汽需汽轮机按 2 倍折算。
- 日照锅炉需昼夜判定与水垢状态存档（`SolarBoiler`）；除垢刷见 `power-steam-boilers-later` 分组。
- 气象传感器需订阅天气系统并接信号线。
