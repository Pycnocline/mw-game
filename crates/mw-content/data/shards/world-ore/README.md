# world-ore 分片

露头、矿床探测器、手持探测仪、远程勘探阵列、矿根钻机与钻机底座，共 23 个 id（Issue #759）。机制在 `crates/mw-oredist/src/world_ore.rs`，玩法测试在 `crates/mw-oredist/tests/world_ore.rs`。

## 字段表（`entries[].fields`）

| 字段 | 适用 | 含义 |
| --- | --- | --- |
| `name`、`class`、`desc` | 全部 | 显示名、登记册类别、说明原文 |
| `main_ore`、`placement`、`hint` | 露头 | 对应主矿、位于矿床正上方地表、外观提示 |
| `level`、`range_blocks` | 探测器、钻机 | 等级与探测范围（方块） |
| `reveals` | 探测器 | 该等级显示的信息 |
| `writes_survey_layer` | 探测器 | 自动写入勘测图层 |
| `equivalent_detector` | 手持探测仪 | 等同的探测器 |
| `period_ms` | 钻机一至三级 | 每块产出的毫秒数 |
| `recipes` | 钻机一至三级 | 无输入；输出 `@deposit_sequence` 表示按所装矿根成分的加权轮转序列取一块；`ms` 为周期；`machine` 为钻机自身 |
| `mount`、`mounted_on` | 钻机 | 底座与安装位置（矿根） |
| `between`、`has_output_port` | 钻机底座 | 夹在钻机与矿根之间，输出口所在 |

## 机制摘要

- 探测范围按水平（x、z）距离、含边界；一级显示位置与主矿，二级加完整成分与深度带，三级加剩余块数与矿根位置；手持探测仪等同一级。
- 钻机按平滑加权轮询出矿，累计相同取成分表靠前者；产出只取决于累计的游戏毫秒。

## 暂定

- `remote_survey_array`（待确认项）与 `drill_t4`–`drill_t6` 标 `provisional: true`。

## 待设计

- 探测范围的距离度量（本分片按水平距离实现，登记册未明说）。
- 探测器、手持探测仪、钻机、底座、勘探阵列的制作配方、材料与能级。
- 远程勘探阵列的覆盖范围、耗时、能耗。
- 钻机四至六级的产出周期（只写明序列规则不变）。
- 钻机是否耗电，以及底座与钻机的结构细节。
- 露头方块的硬度与掉落。
