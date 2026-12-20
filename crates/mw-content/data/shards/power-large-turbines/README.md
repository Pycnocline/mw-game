# power-large-turbines 分片

大型汽轮机控制器、进汽口、冷凝水出口、进汽阀与四种叶轮，共 8 项。数值均取自登记册说明列，没有暂定项。

## 字段表

| 字段 | 适用条目 | 含义 |
| --- | --- | --- |
| `fields.structure` | 汽轮机方块 | 结构角色：`large` 控制器、`port` 端口、`function` 功能方块 |
| `fields.rotors` | 控制器 | 可装叶轮 id |
| `fields.uses_valve` | 控制器 | 按哪个进汽阀设定进汽 |
| `fields.buffer`、`fields.when_full` | 进汽口、冷凝水出口 | 满罐时的行为：进汽口上游节流，出口少进汽 |
| `fields.water_ml_per_10_ml_steam` | 冷凝水出口 | 每进 10 毫升汽排出的水毫升数 |
| `fields.min_f_permille`、`max_f_permille`、`default_f_permille` | 进汽阀 | 设定范围与默认值，相对叶轮最佳流量 F 的千分比 |
| `fields.adjustable_in_ui` | 进汽阀 | 可由界面调节 |
| `fields.best_flow_ml_s` | 叶轮 | 最佳流量，毫升/秒 |
| `fields.peak_efficiency_pct` | 叶轮 | 峰值效率，百分比 |
| `fields.life_hours` | 叶轮 | 寿命，游戏小时 |

规则见 `mw_thermal::power_large_turbines`，汽轮机运行沿用 `turbine::Turbine`。

## 待设计

- 进汽罐容量、汽轮机结构尺寸与发电口数量：Issue 未给出，没有编造。
- 效率曲线形状与老化后的降效：沿用 `rotor::efficiency_permille` 现有公式，登记册只给最佳流量、峰值效率与寿命。
- 叶轮与各汽轮机方块的合成配方：未给出，没有 `fields.recipes`。
- 叶轮更换的界面与磨损显示：留给接线方。
