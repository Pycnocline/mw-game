# industry-circuits 分片

组号 `industry-circuits`，34 个 id，厂房机制在 `mw-enclosure`、`mw-plant-hall`、`mw-plant-line`，清单测试在 `crates/mw-machine/tests/industry_circuits.rs`。数值只取自登记册说明列，无条目标 `provisional`（说明列没有“暂定/提议”字样）。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:plant_terminal_wafer` | 晶圆厂终端，开工最低洁净度 90 |
| `base:plant_filter_t1`..`_t3` | 嵌在外壳里的过滤单元：`purity_cap` 95、99、100，`airflow` 500（暂定） |
| `base:plant_terminal_reactor` | 反应堆厂房终端，大堆芯在它的厂房里才能开满功率 |
| `base:wafer_saw_t5`..`_t7`、`base:wafer_stepper_t5`..`_t7` | 厂房内设备（信息时代起）：硅棒切晶片、晶片与蒸馏水制芯片 |
| `base:cleanroom_panel` | 洁净车间的密封围壁（无数值） |
| `base:cleanroom_door` | `open_purity` 70：开门瞬间洁净度降到 70（原本更低则不变） |
| `base:filter_t1`..`_t3` | `purity_cap` 95、99、100 |
| `material:silicon` | 加工档 3，硬度 6，导电，晶体；破片以碎晶返还 |
| `base:fines_silicon` | 副产物：芯片少出的部分返还，粉碎后重新拉晶 |
| `base:wafer_g2`..`_g4` | `generation`；配方输入 `material:silicon`，数量 `null` |
| `base:chip_g2`..`_g4` | `batch_chips` 8，`yield_by_purity`，良率在开工时锁定；配方输入晶片，产出芯片与碎晶（碎晶 = 8 减实际片数） |
| `base:discrete_part` | 第 1 代控制板的配方原料（无数值） |

## 实现取舍

- 良率只在开工时读一次洁净度，批次进行中开门不改已锁定的片数。
- 厂房规则见 `docs/design/industry-core/circuits.md` 第 2 节；开门方块与门的开关尚未接。

## 待设计（说明列未给出，不编造）

- 各档设备的用电与工时（现为暂定值）。
- 分立元件的来源与数量。
