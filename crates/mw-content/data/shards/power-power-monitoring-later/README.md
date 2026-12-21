# power-power-monitoring-later 分片

电力监控后期内容 12 项：电网计量表、报警灯与蜂鸣器、信号线、读数探针、控制台与警示牌与电网标牌（装饰）、电力护目镜、断电记录仪、手持信息屏、配置卡。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 类别：`monitor`、`tool`、`decor`、`machine` |
| `fields.inline` / `fields.shows` / `fields.windows_s` | 计量表串在线路中，显示通过功率与窗口累计；窗口秒数沿用 10 秒、1 分钟、10 分钟、1 小时 |
| `fields.driven_by` / `fields.output` | 报警器由控制信号驱动；灯显示原因，蜂鸣器出声 |
| `fields.carries` / `fields.rules_in` | 信号线送阈值开关信号，具体规则在逻辑与控制篇 |
| `fields.reads` / `fields.handheld` | 读数探针手持查询读数与等待原因 |
| `fields.function` | 装饰方块无功能 |
| `fields.cable_color_by` / `fields.device_overlay` | 护目镜按占用给线缆着色，设备头上浮出功率与等待原因 |
| `fields.record_span_hours` / `fields.records` | 断电记录仪保留时长（24 小时）与每条记录的内容 |
| `fields.binds` / `fields.read_only` | 手持信息屏绑定的信息屏与只读 |
| `fields.copies` | 配置卡复制的配置项 |

规则见 `mw_gridstore::power_monitoring_later`，计量沿用 `mw_gridstore::Meter` 与统计窗口。说明列没有“暂定”或“提议”，因此没有 `provisional` 条目。

## 待设计

- 线缆按占用着色的色阶与阈值：Issue 未给出，模块只提供 `occupancy_permille`。
- 断电记录仪的条数上限与同一事件的合并规则：未给出（现按时间过滤、不限条数）；“正好满 24 小时即过期”是本实现的取整约定，需要确认。
- 报警灯“越限”的判定阈值来自阈值开关，不在本组；报警蜂鸣器的音色与持续方式未给出。
- 手持信息屏的绑定距离与刷新频率、读数探针的探测距离：未给出。
- 全部条目的配方：Issue 未给出，没有 `fields.recipes`。

## 接线时需要的东西

- 方块与物品登记、贴图与模型、界面（计量表读数、记录仪列表与点选后的世界标记、护目镜覆盖层、手持屏）。
- 电网计量表需在 `GridMeter::pass` 里接电网段每刻的通过功率；线缆连接外观另有工作线程，本组未碰。
- 断电记录仪需订阅电网的暂停与断电事件并调用 `OutageRecorder::record`；存档需编码事件列表（本模块尚无存档格式）。
- 配置卡需把 `DeviceConfig` 映射到各设备（阈值开关、优先级调节器、信息屏）的真实配置。
- 信号线、报警器需接逻辑与控制篇的信号系统。
