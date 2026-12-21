# endgame-cls-decor-later 分片

终局类的 32 个装饰方块：恒星熔炉外观件、耐星陶瓷建材与旧损、雕纹、苔覆变体、三种合金的格栅与储物块、真空玻璃块、解析炉与储能塔与催化管线的装饰件、致密核展示件、勋章陈列柜等。纯数据，没有机制模块。阶段为首版之后（later）。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 无档位，不写 |
| `provisional` | 全部为 false：说明列没有“暂定”“提议” |
| `fields.class` | 均为 `decor` |
| `fields.structural` / `replaces_shell` | 均为 false：装饰块不参与结构成形，也不能替代外壳（终局内容清单第 10 节通则） |
| `fields.role` | 作用：`block`、`brick`、`pillar`、`grate`、`glass`、`lamp`、`conduit`、`panel`、`frame`、`plinth`、`walkway`、`display`、`antenna` |
| `fields.place` / `use` / `look` / `variant_of` | 说明列写明的摆放位置、用途与外观，变体指明所依的基础砖或块 |
| `fields.glow` / `light` / `transparent` | 发光、高亮度光源、透明 |
| `fields.load_bearing_look` | 承重外观柱：外观上承重，不参与结构 |
| `fields.conducts_heat` / `burns_fuel` / `produces_heat` / `stores_fluid` / `stores_energy` | 展示与导管类的“不传热、不耗燃料、不产热、不存流体、不存能量”，均为 false |
| `fields.brightness_follows_batch_progress` | 解析炉环灯带亮度随批次进度做外观变化，不参与结构 |
| `fields.holds_dense_cores` / `shows` | 展台摆放致密核 1 颗；展墙与陈列柜展示的内容 |
| `fields.recipes` / `unpack` | 三种合金块与原初合金柱：九锭压成一块（或一根）；合金块可拆回九锭（出自循环 L50）。`machine` 与 `ms` 为 `null`，说明列未给 |
| `fields.storage` / `building` | 合金块兼作储物与建筑块 |

## 待设计

- 合金块与原初合金柱的压制机器、耗时：未给。原初合金柱是否能拆回九锭：说明列只写“九锭压成”，未给拆回，没有写 `unpack`。
- 星光灯的亮度数值（`light_level` 为 `pending`）、灯带亮度随批次进度的分级与色彩：未给。
- 其他装饰块的合成配方（耐星陶瓷块、砖、柱、玻璃块、格栅等）：说明列没有给，未编造。
- 旧损、雕纹、苔覆三种陶瓷变体与基础砖的互相转换：未给。
- 碰撞盒、方向、可否堆叠、挖掘硬度、掉落：未给，由方块登记决定。

## 接线时需要的东西

- 方块登记：32 个 id 登记到 `blocks.json`（含朝向与碰撞盒），贴图与模型另做。
- 物品登记：每个方块的放置物品；合金块的压制与拆回配方等机器与耗时定了再补进配方表。
- 结构检查必须忽略这些方块：不计入外壳缺格，也不能替代外壳。
- 解析炉环灯带的亮度读解析炉批次进度（`resolver::Active` 的进度与批时长）；其余展示件不读任何状态。
