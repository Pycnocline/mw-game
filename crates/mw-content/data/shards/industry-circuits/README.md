# industry-circuits 分片

组号 `industry-circuits`，20 个 id，机制在 `crates/mw-machine/src/industry_circuits.rs`，测试在 `crates/mw-machine/tests/industry_circuits.rs`。数值只取自登记册说明列，无条目标 `provisional`（说明列没有“暂定/提议”字样）。

## 字段表

| 条目 | 字段 |
| --- | --- |
| `base:cleanroom_controller_t3`..`_t6` | `manages`：洁净度升降、开工良率锁定；`yield_by_purity`：99 以上 8 片、95 至 98 为 7、90 至 94 为 6 |
| `base:cleanroom_panel` | 洁净车间的密封围壁（无数值） |
| `base:cleanroom_door` | `open_purity` 70：开门瞬间洁净度降到 70（原本更低则不变） |
| `base:filter_t1`..`_t3` | `purity_cap` 95、99、100 |
| `material:silicon` | 加工档 3，硬度 6，导电，晶体；破片以碎晶返还 |
| `base:fines_silicon` | 副产物：芯片少出的部分返还，粉碎后重新拉晶 |
| `base:wafer_g2`..`_g5` | `generation`；配方输入 `material:silicon`，数量 `null` |
| `base:chip_g2`..`_g5` | `batch_chips` 8，`yield_by_purity`，良率在开工时锁定；配方输入晶片，产出芯片与碎晶（碎晶 = 8 减实际片数） |
| `base:discrete_part` | 第 1 代控制板的配方原料（无数值） |

## 实现取舍

- 良率只在开工时读一次洁净度，批次进行中开门不改已锁定的片数；实际片数加返还碎晶数恒为 8。
- 洁净度上限取滤芯的上限；换滤芯时超出新上限的洁净度降到新上限。
- 升降洁净度的点数由调用方传入，规则只做上限与下限截断。

## 待设计（说明列未给出，不编造）

- 洁净度每刻上升、下降的速率，以及各控制器档位（t3–t6）的差异。
- 洁净度低于 90 时的行为（实现为不能开工）。
- 世代 g2–g5 与控制器档位的对应；晶片和芯片配方的硅、晶片用量、耗时、功率。
- 碎晶“每 8 片少出的部分”的单位换算（实现按片数 1:1 返还碎晶个数）。
- 洁净壁板的围合判定规则（面积、密封条件）；分立元件的来源与数量。
