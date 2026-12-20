# bio-breeding-genome 分片

新增树种的树苗、原木与树叶，蜂群三类个体、三种蜂巢与蜂产品，野生来源，农场管理器与边框，四种气候罩，木制蜂箱、鉴定台与离心机，共 34 项。规则见 `mw_genome::bio_breeding_genome`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 登记册类别与条目作用 |
| `fields.tree` | 树种：`resin`、`fruit`、`frost`、`palm` |
| `fields.temp_center`、`fields.temp_tol` | 耐温中心档与容差（寒 0、凉 1、温 2、暖 3、炽 4） |
| `fields.band` | 说明列“X至Y”的适生温度带，含两端 |
| `fields.humid_min` | 要求的最低湿度档（常 1、湿 2）；仅树脂树写了“湿润区” |
| `fields.main_output` | 树苗主要产出的角色名 |
| `fields.loci` | 树苗基因位名列表，或蜂的基因位个数 |
| `fields.breed`、`center_temp`、`center_humid` | 蜂种及其中心温湿档 |
| `fields.base_milli`、`fields.extra_milli` | 每周期产物千分件；`extra_milli` 为附带的另一产物 |
| `fields.cycle_ms` | 木制蜂箱周期毫秒 |
| `fields.honey_quarters` | 鉴定台每次消耗的蜂蜜，1/4 份 |
| `fields.side_min`、`fields.side_max` | 农区边长范围，格 |
| `fields.axis`、`fields.band_shift` | 气候罩作用的轴与平移档数 |
| `fields.recipes` | 配方：`inputs` 为 `[物品, 数量]`，`unit: quarter` 表示数量以 1/4 份计 |

`provisional: true` 的条目：无（说明列没有“暂定”或“提议”；升温罩、离心机标“补充项”，数值之外的缺口见下）。

## 待设计

- 树脂树与暖榈的适生带（暖至炽，3 至 4）与耐温“暖±1”（2 至 4）不一致；规则同时给出 `band` 与 `temp_window`，由接线方择一。
- 树苗五个基因位的取值表、结果性状“高”的阈值、材积大小的数值：登记册未给。蜂的六个基因位名与取值同样未列。
- 野生蜂巢的雄蜂数（“若干”）、按气候取品种的判定：规则按离中心档距离最近、相等取原野，登记册只说“按区域气候”。
- 离心机的产物份量与耗时，农场管理器的肥料与水耗量，气候罩的范围与功率，木制蜂箱放入后的寿命：未给。
- 鉴定台“另一份等位”按基因位记入已鉴定位，一次鉴定一个基因位。
- 树苗、蜂的各类原木加工配方（木板与燃料的数量）：未给。
