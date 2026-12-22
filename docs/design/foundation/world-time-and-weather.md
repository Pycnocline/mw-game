# 世界时间与天气（底座环境接口）

> 关联 Issue：#979
> 依据：[决策 0005](../../decisions/0005-sandbox.md)（G3 `/time set` 不改生产时钟）、[决策 0006](../../decisions/0006-foundation.md)（整数毫秒与确定性模拟）、[决策 0007](../../decisions/0007-platform-and-dlc.md)（底座不认识具体玩法包）。

## 1. 问题与现状（基线 `3653bfa`）

复核现有代码后，环境与昼夜能力分散在三处，且没有统一底座状态：

- `client/src/voxel/sky.rs`：纯函数 `DayCycle(f32)` 按一天中的比例（`0.0` 午夜、`0.25` 日出、`0.5` 正午、`0.75` 日落）计算天空色与太阳方向，不含天气。
- `client/desktop/src/overlay/clock.rs`：桌面端局部 `DayClock`（24 小时浮点、`DAY_SECONDS = 600`、默认 `07:12`），只服务本地聊天 `/time`（定义于 `client/chat/src/spec.rs`）和叠层显示；不随存档保存，也不经网络同步。
- `client/play/src/life.rs`：负责生命值与重生点，不感知昼夜或天气。
- `crates/mw-thermal/src/weather.rs`：仅在热学规则内部使用的窗口化风力/降雨辅助函数（`WEATHER_WINDOW_MS = 300_000`），不是全底座统一的天气注册表或环境状态。

## 2. 核心设计

### 2.1 模拟时钟与太阳偏移解耦

为严格满足决策 0005 中“调整昼夜不改变累计生产时间，不重放订单”的要求，`Environment` 拆分两个独立字段：

- `sim_ms: u64`：唯一单调推进的模拟时钟，单位为整数毫秒。由 `advance_to(sim_ms, seed, reg)` 推进；**`/time set` 与睡觉绝不修改 `sim_ms`**。
- `solar_offset_ms: i64`：视觉昼夜偏移量，仅由 `set_time_of_day` 与 `try_sleep_to_dawn` 修改。

派生的昼夜相位与天数全部用 `i128` 欧几里得运算计算，杜绝溢出与负数回绕问题：

- `total = (sim_ms as i128) + (solar_offset_ms as i128)`
- `phase_ms = total.rem_euclid(day_length_ms as i128) as u64`
- `day_index = total.div_euclid(day_length_ms as i128).max(0) as u64`
- `is_night = phase_ms < Sunrise || phase_ms >= Sunset`

其中 `TimeOfDay` 的相位比例与 `client/src/voxel/sky.rs`、`client/desktop/src/overlay/clock.rs` 保持一致：`Midnight = 0.0`、`Sunrise = 0.25`、`Day = 0.3`、`Noon = 0.5`、`Sunset = 0.75`、`Night = 0.875`。默认 `DEFAULT_DAY_MS = 1_200_000`（20 分钟）。

### 2.2 开放天气注册表（`WeatherRegistry`）

底座不认识具体玩法包，天气以开放注册表接入：

- `WeatherSpec` 描述稳定标识（`namespace:path`）、天空光扣减（`0..=15`）、降水强度（`0..=100`）、润湿程度（`0..=100`）、是否雷暴、是否允许白天入睡。
- `WeatherRegistry::new()` 内置三项基础天气：`base:clear`、`base:rain`、`base:thunder`。
- 玩法包或内容包可通过 `register(spec)` 登记新天气（如酸雨、沙暴等）。注册时校验 `namespace:path` 格式、拒绝重复标识并校验数值上限。

### 2.3 自然天气周期

- 降雨与雷暴各走一条时间线（`environment::natural_span`），开局为晴。两场之间间隔 10 到 150 分钟；一场雨持续 10 到 20 分钟，一次雷暴 3 到 13 分钟。雷暴只在与降雨重叠时出现，长期约 16% 的时间有雨、约 1.4% 打雷。
- 结果只取决于世界种子与时刻。时间线按 100 个默认昼夜分段抽取，查询任意时刻的开销有上限。自然轮换只含内置三项，玩法包登记的天气只能显式设置。
- 单步快进到 `T` 与分段多次 `advance_to` 到 `T` 得到的状态完全一致。手动 `set_weather` 保持 `WEATHER_HOLD_MS`（20 分钟）后回到自然周期。

降水时寒冷地区和雪线以上的地面会积一层薄雪（`mw_world::snowfall`）。每个已载入区块列每 16 游戏秒轮到一次（各列错开，少重建网格），随机取 8 列，只铺在露天的实心整块上；单机由客户端本地模拟铺，联机由服务端铺。长时间离开后只补最近 10 步。薄层不挡路、不掉物品。没有降水时按同样的分批慢慢化掉（每区块列 48 秒一次）。光伏与集雨桶按所在地区的天气算：降水时光伏出力降到五分之二，干燥地区不受影响；集雨桶只在下雨（不是下雪）的地方接水。

### 2.4 睡觉跳夜

`try_sleep_to_dawn(reg)` 在 `is_night()` 为真或当前天气 `allow_sleep == true` 时成功：仅向前推进 `solar_offset_ms` 至下一次日出并返回跳过的视觉毫秒数，`sim_ms` 保持不变。晴朗白天拒绝入睡并返回错误说明。睡醒时雨和雷暴停止，并按手动天气同样保持 20 分钟。

### 2.5 只读快照与二进制编解码

- `EnvironmentView` 提供给渲染、光照、音效、玩法包消费的只读快照，包含时间相位、是否夜晚、天气标识与环境参数。若已保存的天气所属扩展包未加载，快照退回 `base:clear` 的安全参数并保留原标识字符串。
- `Environment::to_bytes` / `from_bytes` 使用小端固定头（魔数 `MWEN`、版本号 `2`）编码 `day_length_ms`、`sim_ms`、`solar_offset_ms`、天气保持时刻与 `weather` 标识字符串；解码时校验魔数、版本、长度上限、尾部多余字节、`day_length_ms` 边界与 `namespace:path` 格式。版本 `1`（没有保持时刻）仍可读取。

## 3. 拆分计划（3 个 PR）

1. **PR 1（本 PR）**：在 `mw-world` 中新增纯确定性 `environment` 模块（`crates/mw-world/src/environment/`）、设计文档与单元测试。
2. **PR 2**：接入 `mw-wire` 联机快照同步与 `mw-save` 持久化域，并增加跨包回归测试。
3. **PR 3**：在客户端接入天空/光照/音效渲染、`/time` 命令、床/睡觉交互与 `client/play/src/life.rs` 重生点联动（待客户端主干重组完成后合入）。

## 4. 风险与边界

- `mw-world` 保持零外部依赖，不使用线程、墙钟或全局随机状态。
- 本 PR 不替换现有桌面端 `DayClock` 或 `mw-thermal::weather`，避免与进行中的重构冲突；后续 PR 3 再做统一接线。
- 若后续需要支持多区域/维度独立天气（如地块天气面板），可在上层按区域持有独立 `Environment` 实例。
