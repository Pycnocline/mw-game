# bio-cls-module-later 分片

木制蜂箱的六种手工蜂框、工业蜂场的四种模块、温室控制器的三种模块、农场管理器的两种模块，共 15 项。规则见 `mw_crops::bio_cls_module_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 均为 `module` |
| `fields.role` | `hive_frame`、`apiary_module`、`greenhouse_module`、`farm_module` |
| `fields.host` | 插入的机器：木制蜂箱、工业蜂场、农场管理器；温室模块登记册只写“温室控制器”，不写 |
| `fields.durability`、`wear_per_cycle` | 蜂框耐久点数与每个蜂箱周期（20 秒，游戏时间）扣除的点数 |
| `fields.extra_power_per_s` | 追加功率，每秒点数 |
| `fields.max_count` | 同种模块的装入上限 |
| `fields.exclusive_with` | 互斥的模块 |
| `fields.effect` | 效果：`mutation_percent` 突变概率倍率；`mutation: none` 不发生突变；`life_cycles` 寿命改变；`yield_bonus_points` 产出加成（百分点）；`humid_shift`、`temp_shift` 气候带平移档数；`pollinate_radius`、`pollinate_bp`、`pollen_milli` 为 `from`、`to`；`stage_ms_percent` 阶段时长改变；`mutagen_per` 每多少次后代消耗几份诱变剂 |

全部 15 项的登记册说明列都写“提议”，故一律 `provisional: true`。

## 待设计

- 蜂框与模块的合成配方：未给，不含 `recipes`。
- 调湿、调温蜂框平移的方向（升或降）：未给，规则由放置者传入 +1 或 −1。
- 多个蜂框同装时的数量与叠加：未给；规则只按“有稳定则无突变，否则有增变则 ×1.5”处理，不叠乘。
- “产出加成 +20”的单位：按百分点读，即工效 120%；若另有含义需改。
- 蜂箱基础寿命：未给，规则由调用方传入，只算增减。
- 温室生长加速模块装两个时的叠加：未给，规则暂按相加（−50%）。
- 温室模块能否装入哪一档控制器：登记册只写“插入温室控制器”，档位为模块自身档位。
- 施肥模块的“周期”与取肥顺序（物品口、流体口）：未给，规则只给补满的算术。
- 农场管理器两个模块的作物区划分、树苗“按基因位择优”采用哪个基因位：未给，规则只给标识与是否管理树木。
- 蜂场增变模块的诱变剂不足时的行为：未给。
