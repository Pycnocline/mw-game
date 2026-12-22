# 物理模组公共接口与接入指南

状态：随 #2492 落地，遵循[决策 0011](../../decisions/0011-unified-physics.md)与[统一玩法包接线接口](pack-wiring.md)。先覆盖编译期玩法包（`mw-packs`、`mw-play`、`mw-network`），运行期加载器由 #1047 对齐同一份数据契约另案跟踪。

## 1. 依赖边界与分层

- `mw-physics` 是无图形、无窗口、无运行时依赖的纯规则库，不暴露任何外部求解器句柄。
- `mw-runtime` **不依赖** `mw-physics`；编排层 `mw-packs` 依赖 `mw-physics` 汇总各包物理声明。
- 单机宿主（`client/play/src/registry_setup.rs`）与独立服务端（`network/src/authority/pack_wire.rs`）调用同一个 `mw_packs::builtin().build_physics_registry(plan)` 生成冻结 `PhysicsRegistry`，禁止为单个模组添加求解器特判。

## 2. 单位、范围与缺省值

| 字段 / 概念 | 单位与有效范围 | 缺省 / 回退行为 |
| --- | --- | --- |
| `MaterialId` | `"namespace:name"`，非空、无首尾空白 | 未登记材质回退 `base:plain` |
| `static_friction` (`μs`) | 无量纲，有限数且 `>= 0.0` | `base:plain` = `0.90` |
| `kinetic_friction` (`μk`) | 无量纲，有限数且 `>= 0.0` | `base:plain` = `0.75` |
| `restitution` (`e`) | 无量纲，有限数且 `[0.0, 1.0]` | `base:plain` = `0.0` |
| 质量 `mass` | 项目质量单位，有限数且 `> 0.0` | 非正/非有限直接拒绝 |
| 物理时间步 | 有理 `120 Hz`（`dt = 1/120 s`），业务时刻为整数毫秒 `u64` | 6 步恰好等于 `50 ms` |
| 配对默认公式 | `μs = sqrt(μs_a * μs_b)`，`μk = sqrt(μk_a * μk_b)`，`e = min(e_a, e_b)` | 仅未命中覆盖表时生效 |

## 3. 声明注册、冻结与冲突仲裁

在 `PackContent::physics(&self) -> PackPhysics` 中一次性声明新增材质、方块材质绑定与可选的 `MaterialPairOverride`：

```rust
use mw_packs::{PackContent, PackPhysics};
use mw_physics::{MaterialDef, MaterialId};

impl PackContent for TilePack {
    fn physics(&self) -> PackPhysics {
        let grip = MaterialId("sample:grip".to_owned());
        let slick = MaterialId("sample:slick".to_owned());
        PackPhysics {
            materials: vec![
                (grip.clone(), MaterialDef { static_friction: 0.5, kinetic_friction: 0.4, restitution: 0.0 }),
                (slick.clone(), MaterialDef { static_friction: 0.3, kinetic_friction: 0.2, restitution: 0.0 }),
            ],
            block_materials: vec![
                ("sample:tile_grip".to_owned(), grip),
                ("sample:tile_slick".to_owned(), slick),
            ],
            pair_overrides: Vec::new(),
        }
    }
}
```

冻结校验规则（`PhysicsRegistryBuilder::freeze`）：
- **重复键**：重复 `MaterialId` 立即返回 `PhysicsError::DuplicateMaterial(id)`。
- **未知引用**：方块绑定或配对覆盖引用未登记材质时返回 `PhysicsError::UnknownReference(msg)`。
- **非有限/越界**：NaN、Inf、负摩擦、负质量、`restitution > 1` 或持续力 `expires_at_ms <= start_ms` 返回 `PhysicsError::InvalidValue(msg)`。
- **冲突仲裁**：两个包重复覆盖同一规范化材质对 `(a, b)` 或同一方块材质绑定时：
  - 若清单 `deps` 中**无显式依赖关系**（含传递依赖），返回 `PhysicsError::ConflictingPairOverride { a, b, first, second }`。
  - 若后声明包的清单 `deps` **显式依赖**先声明包，放行覆盖并在 `PhysicsRegistry::override_log()` 记录 `OverrideRecord { pair, replaced_pack, active_pack, previous, effective }`。

## 4. 受力请求、幂等与只读查询

模组不得直接覆盖其他对象位姿，所有外力均经权威 `ForceQueue` 提交并按 `(time_ms, source_order, op_seq)` 稳定排序结算：

- `ForceRequest::Impulse`：按 `(caller_pack, op_seq)` 幂等去重；重复提交返回 `Ok(false)` 且不再叠加。
- `ForceRequest::Force`：按 `(caller_pack, op_seq)` 去重，仅在半开区间 `[start_ms, expires_at_ms)` 内按与物理步的重叠时长积分，确保不同调度分段（如 120 Hz 单步 vs 50 ms 六步合批）产生一致的速度增量。
- 验权与失效：提交时和结算时均调用 `ForceAuthority::authorize_and_mass(target_id, caller_pack)`；无权限或目标失效返回 `PhysicsError::PermissionDeniedOrStale(target_id)`。
- 只读查询：`query_gravity`、`query_frame_sample` 与 `query_contact` 均无副作用。

## 5. 版本化、存档保护与调试步骤

- 接口契约版本为 `PHYSICS_API_VERSION = 1`。向后兼容的新增字段须提供缺省值；破坏性变更须递增主版本号并在本指南说明迁移方式。
- 移除或禁用玩法包重开存档时，未知扩展域按[统一玩法包接线接口](pack-wiring.md)与存档规则保持休眠不丢弃；已移除包的材质标识通过 `material_or_default` / `block_material_or_default` 安全回退到 `base:plain`，普通世界物理保持完整可用。
- 调试步骤：
  1. 检查 `PackPlan::ordered` 打印的实际启用包列表（确认运行时为空或包含目标包）。
  2. 检查 `PhysicsRegistry::override_log()` 核对覆盖来源与最终有效参数。
  3. 检查 `ForceSettlement::applied_ops` 与 `rejected` 核对幂等去重、排序与验权结果。

## 6. 对 #1047 运行期 WASM ABI 的映射要求

运行期加载器（#1047）复用本接口的同一份数据语义，线性内存 / 值类型 ABI 须满足：

1. 只映射稳定值结构：`MaterialId`（UTF-8 字符串）、`MaterialDef`（3 × `f32`）、`MaterialPairOverride`、`ForceRequest`（含 `caller_pack` 与 `op_seq`）、`ContactResult`、`FrameSample` 与 `PhysicsError` 错误码；禁止暴露 Rust 结构体布局、指针或内部求解器句柄。
2. 宿主在 ABI 边界强制执行与 Rust 入口相同的有限性、范围、依赖仲裁与验权校验；WASM 模块不得读取墙钟、随机源或直接写入其他对象位姿。
3. 所有受力提交与查询须计入燃料/配额预算，并由权威宿主统一按 `(time_ms, source_order, op_seq)` 结算，保持单机与独服结果一致。
