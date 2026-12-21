# industry-structures-later 分片

组号 `industry-structures-later`，9 个 id，机制在 `crates/mw-structure/src/industry_structures_later.rs`，测试在 `crates/mw-structure/tests/industry_structures_later.rs`。数值只取自登记册说明列，说明列没有“暂定/提议”字样，所以无条目标 `provisional`。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `material:chromium` | 加工档 3，硬度 8，不导电，金属，炉衬与不锈钢 |
| `material:tungsten` | 加工档 5，硬度 9，不导电，金属，最高温炉衬与终局件 |
| `base:powder_carbon` | 物品（副产物），`sources`：烟尘再处理，或由煤直接粉碎 |
| `base:hot_ingot` | 物品（副产物），`min_recipe_mdeg` 2,000,000（2,000 度，毫度），带材料标记，只能进冷却位，冷却后变回对应的锭 |
| `base:shell_window` | 装饰块，透明，可替换结构外壳格，`affects_forming` 假 |
| `base:hazard_plate` | 装饰块，标记高温或放射区域，地板与墙面 |
| `base:pipe_rack` | 装饰块，成排固定管道与线缆 |
| `base:port_void` | 结构输出端口，`default_enabled` 假；输出满时销毁多余部分、不停批；销毁量逐批记入订单“销毁损耗” |
| `base:nitrogen` | 流体，空分机所得；通入冶炼炉后同层炉衬多支撑 5 批（`furnace_extra_batches`）；可做低温冷却备用介质；排空量单列损耗 |

## 实现取舍

- 热锭：配方温度不低于 2,000 度的产物为热锭，只能放进冷却位，放别处被拒绝；冷却后变回同材料的锭（`Product`）。
- 销毁口：关闭时输出放不下就停批（`Blocked`）；开启时多余部分被销毁，每批的销毁量记一条（`VoidPort::log`），合计即订单的销毁损耗。
- 氮：换新耐火砖的那一刻氮在通，该窗口为 20 + 5 = 25 批；窗口中途断氮不缩短（说明列只写“同层炉衬多支撑 5 批”，没写中途断氮）。排空量单列，不混入别的损耗（`NitrogenLoss`）。
- 观察窗：`with_window` 让蓝图所有外壳格也接受窗块；成形判断只看格子里是不是被允许的方块，所以窗块填外壳位不影响成形，端口格不动。

## 待设计（说明列未给出，不编造）

- 铬、钨的来源矿与冶炼配方；钨作为终局件的具体用途。
- 碳粉的烟尘再处理比例与由煤粉碎的比例。
- 氮的每批用量、与炉温的关系，以及作低温冷却介质时的换算；氮从空分机到冶炼炉的接口。
- 销毁口“按声明销毁”的声明项（是否限额、是否分流体与物品）与所属控制器档位。
- 观察窗在结构里能替换哪些外壳位（实现为全部外壳位）；警示板与管线架的具体行为只有外观，没有机制。

## 接线时需要

- 方块登记：`shell_window`、`hazard_plate`、`pipe_rack`、`port_void` 的方块、贴图与模型；窗块的方块编号要传给 `with_window`，蓝图加载处调用。
- 结构接线：销毁口要作为输出端口的一种进蓝图；订单的“销毁损耗”行读 `VoidPort::log`。
- 冶炼炉接线：耐火砖扣取处用 `ShieldedLiner::try_start` 代替 `LinerWear::try_start`，并传入氮是否在通。
- 冷却位：冷却位的物品口要在放入前用 `Product::fits(Place::Cooling)`，冶炼炉出料时用 `Product::of`。
- 材料物品：铬、钨的材料形态物品；`base:powder_carbon`、`base:hot_ingot` 的物品登记；`base:nitrogen` 的流体登记。
