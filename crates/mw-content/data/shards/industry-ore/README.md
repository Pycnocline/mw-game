# industry-ore 分片

组号 `industry-ore`，20 个 id，机制在 `crates/mw-machine/src/industry_ore.rs`，测试在 `crates/mw-machine/tests/industry_ore.rs`。数值只取自登记册说明列。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:furnace`、`_t2`、`_t3`（block） | `tier` 1–3；`fields.recipes`：矿石直接熔成锭并产出 `base:slag`（数量为 `null`，待设计） |
| `base:washer_t1`..`_t4` | `tier` 1–4；配方：破碎矿石分出粉与 `base:tailings` |
| `base:separator_t3`..`_t6` | `tier` 3–6；配方：尾砂补收主产物、伴生与痕量成分 |
| `base:outcrop_<矿石>` | `fields.ore` 矿石键；矿床正上方的少量地表方块，外观提示主矿。计划清单只含 bauxite、chromium、uranium 三种 |
| `material:quartz` | `tier` 1（加工档），`hardness` 7，`conductive` false，`class` crystal，`forms` 5 |
| `base:slag` | `recoverable` false，`own_order_line` true：声明损耗，不可回收，订单单列 |
| `base:tailings` | `recoverable` true，`storable` true：可先存后补收 |
| `base:prospector_t1`..`_t3` | `radius` 48/96/160；`shows`：一级位置与主矿，二级加成分，三级加剩余块数与矿根；`writes_to` 游戏内地图 |

配方里 `[名称, null]` 表示数量待设计；形态名（ore、ingot、powder 等）为通用名，尚无独立 id。

## 待设计（说明列未给出，不编造）

- 熔炉、洗选机、尾砂分离机各档的产出配比、耗时、功率、温度和能级差异。
- 炉渣与尾砂占产出的比例；分离机对主产物、伴生和痕量的补收率。
- 露头的数量、高度与分布；其余矿种（计划清单之外）的露头。
- 石英“五种形态”各是什么。
- 探测器的距离度量（实现暂用三维直线距离，边界含）、成分的表示、扫描耗时与冷却。
- 无条目标 `provisional`：说明列没有“暂定/提议”字样。
