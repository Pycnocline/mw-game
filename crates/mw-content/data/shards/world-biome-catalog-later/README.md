# world-biome-catalog-later 分片

地貌带后期 16 项：镰刀 3 档、地貌带罗盘、地貌带图鉴、硬土层、四种树苗、六种地貌带植物。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.area`、`targets`、`excludes` | 镰刀：一次割取 3 × 3，只割植物特产与芦苇，晶簇不受影响 |
| `fields.wear_per_use` | 镰刀每次损耗，暂定 4、2、1（档位越高越不易损耗），标 `provisional` |
| `fields.select`、`points_to`、`none_found`、`guarantee_failure` | 罗盘：选已见地貌带，指向最近一处，找不到不指向，保底失败时给方向 |
| `fields.lists`、`undiscovered_shows` | 图鉴：列全部地貌带，未发现的只显示气候格 |
| `fields.under`、`slowdown`、`drops` | 硬土层：干草原与赤砂带地表下，挖掘较慢（暂定 2 倍），破碎得泥土 |
| `fields.grows` | 树苗长成的原木，橡树对应 `base:log`，其余对应三种地貌带原木，原木标识暂定 |
| `fields.indicates_biome` | 地貌带植物对应的地貌带，暂定映射 |

规则见 `mw_worldgen::world_biome_catalog_later`。

## 待设计

- 镰刀耐久与每档损耗数值、合成：只写了“档位越高越不易损耗”，数值为暂定。
- 硬土层厚度与挖掘耗时：没有给出，倍数为暂定。
- 树苗的生长时间、光照条件与成树形状：没有给出。
- 六种植物与六个地貌带的对应：说明只写“六类地貌带各一种”，映射为暂定。
- 罗盘的搜索半径与图鉴的特产列表来源：没有给出，由调用方传入。
