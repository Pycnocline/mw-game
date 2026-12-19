# 生物（Actor）生命周期与底座边界设计

**状态**　方案已定稿，PR 1 落地 `mw-runtime` 底座存储与被动生物单测（关联 `#975`）。

## 1. 背景与现状复核（`3653bfa`）

- `crates/mw-combat/src/mobs.rs` 已定义 `MOBS_JSON`、`HOSTILE_SPAWN_MAX_LIGHT`、`can_spawn_hostile`、`Ability`、`MobKind`、`Variant`、`MobTable`、`DataError`，但仅被 `apps/mw-headless/Cargo.toml:18` 通过 `mw-mod-combat` 引入，`client/` 下无任何包依赖战斗规则库。
- `crates/mw-runtime/src/store/entities.rs` 仅提供通用的实体编号表（`Entity`、`Entities`）与组件稀疏集（`EntityStore<C>`），缺少面向世界生物的统一生命周期、区块停放、被动位移与增量同步契约。
- `crates/mw-runtime/src/registry.rs` 与 `crates/mw-runtime/src/remap.rs` 已分别提供 `Handle` / `NameTable` / `Registry` 与双向槽位转换 `NameRemap`。
- 决策 0005 的 G4（`docs/decisions/0005-sandbox.md:21`）要求验证环境与生物在离开与返回后的状态。

## 2. 底座与玩法包边界（决策 0007）

遵循单一依赖方向：玩法包依赖底座，底座不依赖也不认识任何玩法包。

| 能力域 | 归属层 | 职责与边界 |
| --- | --- | --- |
| 通用实体记录与编号 | 底座（`mw-runtime`） | `ActorBook` 维护单调递增 `id`、种类 `Handle`（注册表种类 `"actor"`）、整数位姿 `ActorPose`、留存策略 `Residency` |
| 碰撞占位与被动巡游参数 | 底座（`mw-runtime`） | `ActorSpec`（`half_width_mm`、`height_mm`、`speed_mm_s`、`residency`），不含生命值、护甲或技能字段 |
| 区块分桶与卸载/重载 | 底座（`mw-runtime`） | 按 `16×16×16` 区块（`1 方块 = 1000 毫米`，负坐标向下取整）分桶；`Persistent` 停放入持久桶并可原样唤醒，`Ephemeral` 卸载即销毁 |
| 确定性被动位移 | 底座（`mw-runtime`） | `step_passive` 纯整数演算（`i128` 欧几里得余数累积 + 事件边界拆分），分段与单步推进结果严格一致 |
| 存读档与名称表映射 | 底座（`mw-runtime`） | 带版本号的二进制编解码，经 `NameRemap` 映射种类句柄；未知或未装配种类直接报错，绝不回退到 0 号槽位 |
| 增量同步契约 | 底座（`mw-runtime` -> `mw-wire`） | 产出 `ActorDelta`（`Spawned` / `Moved` / `Removed`），由后续 PR 经网络层按名称表对齐后广播 |
| 敌对 AI、刷新条件 | 玩法包（`mw-combat` 等） | `can_spawn_hostile` 光照阈值、索敌、追击、技能（`Ability`）、巡逻编组 |
| 伤害、掉落、饲养遗传 | 玩法包（`mw-combat`、`mw-husbandry`） | `DropRule`、`GuardLink`、驯养进度、繁殖与基因遗传 |

## 3. 留存与区块停放语义

- `Residency::Persistent`：适合驯养动物、重要 NPC 或需跨远行保存的生物。区块卸载时移入 `parked` 桶，不参与活跃遍历与被动位移，并向观察者发送 `ActorDelta::Removed`；区块重载时恢复活跃并发送 `ActorDelta::Spawned`。
- `Residency::Ephemeral`：适合临时刷出的游荡实体。区块卸载时直接丢弃记录与余数，发送 `ActorDelta::Removed`；区块重载时不恢复。
- `len()` / `is_empty()` / `get(id)` / `in_chunk(chunk)` 均以活跃集为口径；`parked_len()` 单独统计停放桶中的记录总数。
- `unload_chunk` 与 `load_chunk` 均具备幂等性：重复卸载不会重复移除已停放记录，重复重载不会重复生成。

## 4. 持久化与 `NameRemap`

- 编码格式（版本 `1`，小端）：
  1. `version: u32`（`0` 或大于当前版本均报错）；
  2. `next_id: u64`；
  3. 活跃记录数 `u32` 及按 `id` 升序排列的记录；
  4. 停放记录数 `u32` 及按 `(chunk, id)` 升序排列的记录。
- 每条记录包含：`id: u64`、`kind_slot: u32`、`pos_mm: [i32; 3]`、`vel_mm_s: [i32; 3]`、`yaw_mdeg: i32`、`residency: u8`、`next_turn_ms: u64`、`rem: [i32; 3]`。
- 解码时若传入 `Some(remap)`，通过 `remap.runtime("actor", slot)` 把存档槽位换算为当前运行期句柄；遇到缺失条目直接返回 `Err`，避免把未知生物误还原为 0 号种类。
- 校验规则：拒绝重复 `id`、`id >= next_id`、非法 `residency` 字节、超出 `0..1000` 的余数、超上限的记录计数以及尾部多余字节。

## 5. 确定性被动移动

- 使用 8 个纯整数方向表（千分比单位向量与毫度朝向角），配合纯整数哈希 `mix64(seed, id, cursor)` 决策转向方向与间隔（`1000..3000 ms`）。
- 推进区间 `[now_ms, now_ms + dt_ms)` 按 `next_turn_ms` 切分，每段以 `i128` 计算 `vel * seg_ms + rem`，通过欧几里得除法更新毫米坐标与 `[0, 1000)` 余数，避免负速度截断偏差与浮点漂移。
- 跨区块边界时自动迁移 `by_chunk` 桶并清理空桶；仅当位姿发生实际变化时按 `id` 升序发出 `ActorDelta::Moved`。

## 6. 联机增量契约（供 PR 2 对接）

- 服务端维护权威 `ActorBook`，将 `spawn`、`remove`、`unload_chunk`、`load_chunk`、`step_passive` 返回的 `Vec<ActorDelta>` 按兴趣区块（AOI）分发。
- 握手阶段同步 `"actor"` 种类名称表，客户端按名称建立本地映射，禁止直接假设双方句柄编号一致。

## 7. 拆分与验证计划

| 阶段 | 范围 | 验收标准 |
| --- | --- | --- |
| PR 1（当前） | 本设计文档 + `mw-runtime` `ActorBook` + 被动生物单元测试 | 覆盖生成/移除、分段与单步确定性、区块卸载/重载（持久停放 vs 临时清除）、前插新种类后的 `NameRemap` 存读档、增量序列核对 |
| PR 2（后续） | `mw-wire` / `network/` 名称表同步与增量广播 | 联机双端按名称映射 `"actor"` 句柄，只传递增量包 |
| PR 3（后续，依赖 `#954`） | 客户端插值渲染、命中射线检测与最简被动生物端到端试玩 | 打通决策 0005 的 G4 验收场景 |
