# endgame-cls-component-2 分片

致密晶块与切片、四种原初部件、区域取芯钻七档、区域样本七档、手制催化瓶，共 21 项（展开 21 个 id）。规则见 `mw_endgame::endgame_cls_component_2`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 档位 |
| `provisional` | 原初部件四项为 true（微粒与星痕结晶耗量出自提议），其余为 false |
| `fields.class` | 均为 `component` |
| `fields.material` / `form` / `micro` / `alias` | 致密晶体的材料、形态、含量（微份）与别名（晶块、切片） |
| `fields.final_stage_of` | 原初部件是哪些设备或层级的最后一级部件 |
| `fields.particles_per_core` | 每件另耗星际微粒 4 份（提议 C） |
| `fields.star_mark_crystals` | 稳定芯、汇聚芯另耗星痕结晶各 2 枚，环芯与单元芯为 0 |
| `fields.threshold_n` | 单元芯从第几个单元起需要：说明列只写“第 n 个以后”，为 `pending` |
| `fields.takes_sample_tier` / `on_site_only` | 取芯钻可取样本的等级，需要人在现场 |
| `fields.level` / `regions` / `copyable` | 样本等级；具体区域由区域资源表以数据变体声明，此处为 `pending`；样本不可复制克隆 |
| `fields.capacity_ml` | 手制催化瓶容量：说明列只写“少量”，为 `pending` |

## 待设计

- 原初部件的合成配方（原初合金锭数量、耗时、机器）：说明列只写“最后一级部件”，未给，不写 `fields.recipes`。
- 原初单元芯从第 n 个单元起需要：n 未给。`cell_needs_core(index, from_n)` 把 n 作为参数。
- 稳定芯在第 8 层与“稳定器”各要几件：只写“最后一级部件”，代码按“加第 8 层时需要在手 1 件”实现，数量未给。
- 取芯钻“等级对应可取样本等级”：代码按“钻头等级不低于样本等级”实现；若应为严格相等，需维护者确认。
- 区域样本的各区域变体与样本产出表由世界篇区域资源表声明，尚未合入；`regions` 为 `pending`。
- 手制催化瓶的容量、手工制备的配方与残液放出的用法：未给。
- 致密晶块与切片的配方（原料、耗时）：未给。

## 接线时需要的东西

- 物品登记：21 个 id 登记到物品表，样本与取芯钻按 tier 变体。
- 储能塔加层按钮走 `endgame_cls_component_2::add_layer(&mut tower, has_core)`，成功加到第 8 层后由机器层扣除 1 件稳定芯。
- 解析炉样本口用 `sample_kind(tier, item, yields)` 构造 `SampleKind`，产出表等区域资源表合入后再传入。
- 原初部件制作处按 `PrimalCore::particles()` 与 `crystals()` 扣微粒与星痕结晶；结晶来自 #632 分片的星痕结晶。
