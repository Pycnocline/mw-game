# logistics-misc-2 分片

物流零散条目 2/3，共 42 项：粗物品管与密封粗物品管、粗流体管与四路流体管（各 t0 至 t7）、密封圈、遥接口、定位芯片、定位器、铜箍箱、铁皮箱、钢柜与箱子升级件。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类 |
| `fields.material_factor` | 粗管用料为标准管 3 倍 |
| `fields.packet_max`、`scatter_on_break` | 粗物品管每段一包最多 8 件；拆下时散落 |
| `fields.keeps_cargo_on_break`、`saves_progress`、`seal_part` | 密封粗物品管是封存版：货随件封存并保存进度 |
| `fields.speed_like`、`throughput_like` | 速度与通过量取同档标准管（`base:pipe_t*`、`base:fluid_pipe_t*`） |
| `fields.throughput_factor` | 粗流体管通过量为标准管 4 倍 |
| `fields.channels`、`isolated`、`channel_throughput_num/den` | 四路流体管一格 4 条互相隔离的通道，每条为标准管的 1/2 |
| `fields.items_per_window`、`fluid_ml_per_window` | 遥接口每窗口最多 32 件或 4,000 毫升 |
| `fields.stores`、`grants_access` | 定位芯片写入实体、区域、坐标与接入面，只定位不授权 |
| `fields.slots`、`carry_hook_seal` | 铜箍箱、铁皮箱、钢柜 36、54、72 格；钢柜可用搬运钩整箱封存 |
| `fields.from_tier`、`to_tier`、`in_place`、`keeps_contents` | 箱子升级件就地升一级，内容保留 |

规则见 `mw_logistics::logistics_misc_2`；粗管的数值经 `tier::TierRules` 取得，与标准管同源。

## 待设计

- 配方：说明列没有给出任何配方、耗时或所需机器，本分片不含 `fields.recipes`。
- 各加工档的每段通过时间：说明列只写“同标准管”，具体 1,000、500、250 毫秒的分档沿用现有 `TierRules`，本分片不重复写数。
- 遥接口“每窗口”的窗口长度：说明列未写，代码要求调用方传入。
- 遥接口的距离限制、跨区条件与耗能：没有给出（跨区由同组中继规则处理）。
- 定位器的使用方式与可记录的目标种类：说明列只写“记录目标容器信息”。
- 四路流体管每条通道的体积上限：说明列只写通过量为标准管一半，代码体积也取一半，待确认。
- 铜箍箱、铁皮箱、钢柜的堆叠上限与材质配方：没有给出，升级时由调用方传入堆叠上限。
- 搬运钩封存的具体规则由工具条目负责，不在本组。
