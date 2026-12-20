# logistics-bundled-conduits 分片

复合线槽壳、物品条、流体条、能量条 t0 至 t7、信号条、加速件、线槽护板，共 14 个 id。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.max_lanes`、`lanes`、`default_face`、`default_channel` | 复合线槽壳：一格最多 4 条（物品、流体、能量、信号各一条），默认各面为送入、线号 1 |
| `fields.segment_ms`、`packet_max`、`extract_interval_ms` | 物品条：每段 250 毫秒、一包最多 4 件，抽取面每 500 毫秒取一包 |
| `fields.segment_ml`、`one_fluid_per_channel`、`heat_rating` | 流体条：每段 1,000 毫升，同线号同时只走一种液体，耐温中温 |
| `tier`、`fields.matches_cable` | 能量条：等级与吞吐对应同档线缆（`base:cable_t{n}`），吞吐取 `mw_power::rated_power` |
| `fields.strength_min`、`strength_max`、`arithmetic` | 信号条：传 0 至 15，不做运算 |
| `fields.interval_factor`、`max_per_conduit`、`min_interval_ms` | 加速件：抽取间隔减半，最多 2 个，即 125 毫秒 |
| `fields.look_only`、`changes_connections` | 线槽护板：只改外观，不改连接 |

规则见 `mw_logistics::logistics_bundled_conduits`。

## 待设计

- 各条目的配方数量、耗时与机器：没有给出，本分片不含 `fields.recipes`。
- 流体条的每秒流量：只给了每段 1,000 毫升，规则沿用已有 t0 流体管的流量，待确认。
- “耐温中温”对应哪一档：规则取 `Heat::Warm`，待确认。
- 默认“送入”的完整面模式集合：只知道“送入”与“抽取”两种，其余模式（如禁用）没有给出。
- 线号的取值范围：只知道默认 1，上限没有给出。
- 同格信号条多个来源的合并方式：说明列写“不做运算”，合并规则没有给出。
- 能量条的吞吐数值：说明列只写对应同档线缆，数值来自能量模块已有的额定功率，未在本分片重复。
