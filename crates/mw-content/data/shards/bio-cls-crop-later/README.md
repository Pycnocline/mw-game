# bio-cls-crop-later 分片

后期二十种作物：咖啡、茶、啤酒花、葡萄、甘蔗、亚麻、竹、仙人掌、荧光菇、可可、花生、黄瓜、蒜、葱、甜菜、大麦、棉、葵籽、香草、菇，共 20 项。规则见 `mw_crops::bio_cls_crop_later`，生长、收获、性状沿用 `mw_crops` 已有的 `Plot`、`Traits`、`CropTable`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 均为 `crop` |
| `fields.window` | 气候窗口：`temp` 0 寒、1 凉、2 温、3 暖、4 炽；`humid` 0 干、1 常、2 湿；`*_tol` 为容差 |
| `fields.stages`、`stage_ms` | 阶段数与基础阶段时长（毫秒，长势 0、节奏 100%） |
| `fields.rate_milli` | 基础产量，千分件每次收获 |
| `fields.produce` | 收获物标识，沿用 `base:produce_<键>` |
| `fields.light` | 仅荧光菇与菇有，值 `night`：光照要求“夜” |
| `fields.greenhouse_slot_light_met` | 仅有 `light` 的条目：温室槽内视为满足光照 |

`provisional: true` 的条目：全部 20 项（登记册均标“提议”）。

## 待设计

- 收获物的用途与加工配方（咖啡豆磨粉、榨糖、榨油、纺棉、酿造等）：登记册只写了作物的用途类别，未给任何配方、耗时、机器，`fields.recipes` 未写。
- 光照“夜”的具体昼夜分界与“天光”的取样方式：登记册只说“头顶无天光或夜间”，规则以布尔输入表达（`LightSite`），判定来源由接线方提供。
- 光照不满足时的表现（停长、减速或不能种下）：登记册未给，规则只给出是否满足。
- 作物是否并入各区域作物表、杂交突变表中的行与概率：设计文档提到并入区域表，具体窗口覆盖与概率未给。
- 各作物的种子来源见 `bio-cls-seed-later` 分片。
