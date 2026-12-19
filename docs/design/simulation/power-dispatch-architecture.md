# 配电统一调度架构：按拓扑选算法、缓存失效与线程预算

**状态**　#1066 设计稿（已按 #1066 维护者拍板结论更新）。关联 #1049、#938 第 5 项、总览 #1017；遵循 [0001-simulation.md](../../decisions/0001-simulation.md)、[0006-foundation.md](../../decisions/0006-foundation.md) 与 [0007-platform-and-dlc.md](../../decisions/0007-platform-and-dlc.md)，以及 [module.md](../../standards/module.md)、[threading.md](../../standards/threading.md)、[performance.md](../../standards/performance.md)、[testing.md](../../standards/testing.md)。本阶段只输出架构设计，**不修改任何 `crates/` 代码**，不改存档格式。

**基线代码**　本文所有符号、行号与约束均核对自合入 #1060/#1063/#1064 后的配电基线 `e071d06`（当前仓库 `main` 为 `27d147a`，其间仅合入存档恢复加固 #1061，未改动 `mw-power`、`mw-machine`、`mw-mod-power`、`mw-runtime`）。

**核心结论**：先通过前置独立 PR（`PR-0`）把生产配电规则统一为 `FlowAllocator`（保留 `GreedyAllocator` 公开类型走通用 `solve::allocate`），再把分散在 `Grid::allocate`、`Plant::plan` 与 `plant/reuse.rs` 中的算法选择、缓存与并行逻辑收口为 `mw-power` 内的统一调度层 `Dispatcher`（严格保持 `mw-power` 零外部依赖，且只实现 `Flow` 语义）；用双入口区分“已按标准优先级排序的纯电分配”与“机器侧批窗口探针”，以分量级局部坐标缓存（`topo_epoch` 变更即清空，推迟跨版本继承）+ 跨分量 `Wait` 精确调和保证字节级等价与有界内存，将分量并行放在 `Dispatcher` 层并排入 `PR-5` 桌面 `SimPool` 接入，按 `PR-0 → PR-1a..PR-3 → PR-4 → PR-5` 九个可独立回退的小 PR 演进落地。

---

## 0. 现状与基线实测

### 0.1 已合入与参考分支实测基线

下表汇总仓库已有报告及 #1066 记录的单线程/多线程实测锚点（Linux x86_64，`--release --locked`，摘要与轨迹逐字节一致）：

| 场景与来源 | 规模与拓扑 | 1 线程 | 4 线程 | 8 线程 | 关键备注 |
| --- | --- | ---: | ---: | ---: | --- |
| 万台长干线（#1066 记录，#1060） | 10,000 台 / 500 发电机，拥塞约 7.5% 获电 | 稳态 **9.8 ms**；首步 **55 ms** | — | — | 合入 #1060 前 5,000 台首步为 18.7 s |
| 万台长干线（#1066 记录，#1062 参考） | 同上 | 稳态 **20.6 ms**；首步 **577 ms** | — | — | 已选型弃用其树实现，仅保留缓存/并发思路作参考 |
| 长干线端到端（[long-trunk-1049.md](../../reports/long-trunk-1049.md)） | 2,000 台 / 100 发电机，40×50 ms | 均步 **0.935 ms**（基线 87.45 ms） | **1.271 ms** | — | 4T 反慢 36%，根因在 `Plant::plan` 无效探针（见第 4.5 节） |
| 十万台单源星形推进（[dense-plant-939.md](../../reports/dense-plant-939.md)） | 100,000 台，1 电源，100 支路 | 温步 **0.347 ms**；冷步 **16.639 ms** | **0.139 ms**（冷 8.711 ms） | **0.133 ms**（冷 **7.354 ms**） | 仅推进，命中 `Parallel.window` + 稠密 SoA |
| 十万台单源星形推进加快照（[grid-read-943.md](../../reports/grid-read-943.md)） | 同上 | 温步 **0.431 ms**；冷步 1.688 ms | **0.195 ms** | **0.129 ms** | 推进 + 生产快照全量读取校验 |
| 十万台单源环网编辑（[ring-grid-1049.md](../../reports/ring-grid-1049.md)） | 100,000 节点/机器，单边拆接 + 全读 | P50 **0.817 ms**（冷重建 18.89 ms） | **0.290 ms** | **0.244 ms** | `Ring` 证书增量发布，不重建拓扑 |
| 十万台多源线缆方块（[cable-blocks-1049.md](../../reports/cable-blocks-1049.md)） | 128k 线缆方块，100 电源，100k 机器 | P50 **0.960 ms**（全重建 88.53 ms） | **0.355 ms** | **0.311 ms** | `edit_p50` 仅 **0.035–0.075 ms** |
| 星形事件驱动基线（[production-networks-933.md](../../reports/production-networks-933.md)） | 100,000 台，50 ms × 20 步 | 4,371.4 ms（40 次分配） | — | — | 合并调用降至 2 次后 257.5 ms |

> 注：目前 `docs/reports/` 尚无独立归档的 10k 基准报告（`long-trunk-1049.md` 最大规模为 2,000 台；上表 `10k/500` 数字引自 #1066 实测记录）。各 PR 落地时须同步补齐万台级实测基线。

### 0.2 为何 #1062 比 #1060 慢（设计避坑依据）

对参考分支 #1062（提交 `5f51d50`）与 `origin/main`（#1060，`e071d06`）的逐行对比定位到 4 个决定性根因，直接约束本文取舍：

1. **首步 577 ms vs 55 ms（10.5× 差距）主因（约 500+ ms）**：#1062 的 `TreeRouter`（HLD + 递归 `i128` 懒标记线段树）**缺少树上割边剪枝（`cut`/`crosses`）与单源 `shortfall` 缓存**，对 9,250 台失败负载重复向所有剩余发电机调用 ~2.3×10⁶ 次递归线段树查询（1.5 MB 工作集溢出 L1/L2）且每次都急切执行 `find_bottleneck`，而 #1060 在首条饱和边后用欧拉序区间判据直接剪枝并只做一次 DFS `shortfall`。
2. **首步次因（约 10–15 ms）**：#1062 在 `build_topology()` 内急切构建完整 `ComponentGraph` + CSR + HLD，而 `Blocks::settle_shared` 在首步连续调用 `set_network` 与 `set_terminal_nodes`，导致重复建图与建 HLD。
3. **稳态 20.6 ms vs 9.8 ms（2.1× 差距）主因（约 8.5–9.5 ms）**：#1062 基于较早的 `e6b6d36` 分支，未合入 #1060 将 `Plant::solve` 中 4 个 `BTreeMap` 改为稠密 `Vec<Powered>` 并合并写锁扫描的优化，也仍执行 2 次 `Allocation` 深拷贝。
4. **稳态次因（约 1.5–2 ms）**：#1062 在单分量 100% 缓存命中时仍运行两遍 `partition_loads`、两次 `load_status` 判定、全量 `LoadReq` 拷贝与间接 `scatter_component`。

**本文结论**：**放弃 #1062 的无剪枝 `TreeRouter` 与急切 `ComponentGraph` 构建**；保留 #1060 的欧拉序树剪枝 + 稠密 `Plant::solve` 作为底座，仅吸收 #1062 经过修正后的版本号门控、CSR + 可续跑残差 BFS、传递割集与分量级并发调度思路。

---

## 1. 现状痛点与设计目标

### 1.1 当前配电入口分散点

| 位置 | 当前行为 | 问题 |
| --- | --- | --- |
| [grid.rs](../../../crates/mw-power/src/grid.rs) `Grid::allocate` | 手写 `links.len() >= nodes - 2` 等条件分流 `mesh_dispatch`、`greedy_line` 与通用 `allocator.allocate` | 不感知 `star`/`radial`，每加一种算法都要改多处开关 |
| [alloc.rs](../../../crates/mw-power/src/alloc.rs) `Allocator` | 暴露 5 个重叠开关：`supports_independent_networks`、`supports_flow_windows`、`supports_multi_source_windows`、`supports_greedy_line`、`supports_mesh_windows` | 能力语义纠缠到 `mw-machine` 内部 |
| [collect.rs](../../../crates/mw-machine/src/plant/collect.rs) `Plant::plan` | 手工串接 `allocate_star -> allocate_mesh -> allocate_radial -> advance_to` | 重复探测失败拓扑（`long_trunk` 2k 4T 退化主因） |
| [reuse.rs](../../../crates/mw-machine/src/plant/reuse.rs) `Plant::dispatch` | 机器侧缓存单个 `Decision`，每次全量比较 `GridSpec`、`source_avail`、`store_avail`、`loads` 并深拷贝 `Allocation` | `O(V+E+L)` 比较与稳态堆分配；无分量级局部失效 |
| [components.rs](../../../crates/mw-power/src/components.rs) | 每次 `solve::allocate` 从头重建欧拉序分量结构 | 无拓扑分类复用 |

### 1.2 设计目标与硬约束

1. **严格语义等价（统一 `Flow` 规则）**：经 `PR-0` 统一生产入口为 `FlowAllocator` 后，调度层与所有快路径求解器只需按 `Flow` 语义输出与参考 `Flow` 求解器**逐字段完全一致**的 `Allocation`（含 `LoadResult.wait`、`source_out`、`store_out`、`store_in`、`link_used`）；`GreedyAllocator` 保留公开类型但只走通用 `solve::allocate`。
2. **保护既有十万台热路径**：绝不回归 100k 星形（0.129 ms @ 8T）、100k 环网编辑（0.244 ms @ 8T）、128k 线缆方块编辑（0.311 ms @ 8T）及 `edit_p50`（0.035–0.075 ms）。
3. **有界内存与零分配稳态命中**：单活跃电网有界槽位，禁止无界 `HashMap`；稳态缓存命中返回 `Arc<Allocation>`，不克隆整张 `Allocation`。
4. **线程数无关确定性**：`threads = 1, 2, 4, 8` 下 `Allocation` 与 `World::digest()` 逐字节一致。
5. **底座纯净边界**：`mw-power` 保持零依赖（`set()`）、`#![forbid(unsafe_code)]`、无时钟/线程/IO；调度层不依赖 `mw-machine`；`mw-power-opt`（见 [allocator-opt.md](../power/allocator-opt.md)）保持外部自定义算法旁路。

### 1.3 总体分层架构

```mermaid
flowchart TD
    RT["mw-runtime: ThreadBudget / SimPool / Par (泛型并发原语)"]
    MOD["mw-mod-power / mw-mod-machine: ParExecutor 桥接"]
    MAC["mw-machine: Plant (LoadsVersion, Window/Wiring, ParallelStats)"]
    OPT["mw-power-opt: OptAllocator (Custom 旁路, 完整未拆分输入)"]
    subgraph PWR["mw-power (零依赖, 纯数据入出, forbid unsafe)"]
        GRID["Grid (grid_id, topo_epoch, state_epoch, node_comp, comp_epoch)"]
        DISP["Dispatcher: dispatch_shared / try_dispatch_window / dispatch_reference"]
        IDX["ComponentIndex (按 topo_epoch 懒建, 含 CompDescriptor 与 ComponentClass)"]
        CACHE["DispatchCache (单活跃 grid_id: WholeCacheEntry + Vec<Option<CompEntry>>)"]
        REG["SolverRegistry (静态枚举分派: Star / SingleRing / Tree / MultiSource / Mesh)"]
        REC["WaitReconciler (O(S log S + L_fail) 跨分量 Wait::NoPath 调和)"]
    end
    RT --> MOD --> MAC
    MAC -->|"LoadsVersion(u64) + WindowPolicy"| DISP
    MAC -->|"Custom 完整 AllocInput"| OPT
    GRID --> DISP
    DISP --> IDX
    DISP --> CACHE
    DISP --> REG
    REG --> REC --> CACHE
```

---

## 2. 拓扑分类（Topology Classification）

### 2.1 图模型与预处理规则

分类严格作用在**可用且非自环的边集**之上，**绝不得**直接复用 `Topology::segment_of`（后者仅合并 `LinkKind::Cable` 且忽略欠额线缆与变压器）：

$$E_{\text{usable}} = \{ e \in \text{spec.links} \mid \text{topo.link\_usable}(e) \land e.a \neq e.b \}$$

必须遵守以下边界规则：

| 边界要素 | 处理规则 | 原因（对应现有语义） |
| --- | --- | --- |
| 自环（`e.a == e.b`） | 排除出邻接表与 $E_c$，`link_used` 恒为 `0` | 防止把“树 + 自环”误判为单环或多电源环（[trunk/mod.rs](../../../crates/mw-power/tests/trunk/mod.rs)） |
| 零容量可用边（`capacity == 0 && link_usable`） | **必须保留**在 $E_c$ 与邻接表中 | 阻塞时须报告 `Wait::Link(e)` 而非 `Wait::NoPath`（[components.rs](../../../crates/mw-power/src/components.rs)） |
| 欠额线缆 / 失配变压器（`!link_usable`） | 排除出 $E_c$ | 不可导通；注意线缆 `segment_of` 仍可能给其端赋予电压，无电源可用分量上仍可能有 `TermStatus::Ok` 负载 |
| 可用变压器（`LinkKind::Transformer`） | **必须保留**在 $E_c$ | 连通分量跨越合法变压器，保持双向导通语义 |
| 已退役 / 越界终端（`port.node >= spec.nodes` 或 `usize::MAX`）与非 `Ok` 终端 | 排除出 $S_c$、$T_c$ | 防止对 `node_comp[port.node]` 越界 panic（[grid.rs](../../../crates/mw-power/src/grid.rs) `retire_*`） |

### 2.2 分量描述符与五类判据

对每个连通分量 $c$，计算描述符 `CompDescriptor`：节点数 $V_c$、有效边数 $E_c$、环数 $\mu_c = E_c + 1 - V_c$、`Ok` 电源数 $S_c$、`Ok` 储能数 $T_c$、`has_transformer`、`has_parallel_edges`、`max_degree`、`tree_diameter_est` 与最小节点编号 `root_node`（作为确定性排序锚点）。

按以下互斥优先级归入五类 `ComponentClass`：

| 类别 | 精确判据 | 默认首选求解链（失败返回 `None` 依次回退） | 典型场景 |
| --- | --- | --- | --- |
| `Star`（星形） | $\mu_c = 0 \land V_c \ge 2 \land S_c = 1 \land T_c = 0 \land \neg\text{has\_tx} \land \neg\text{has\_parallel}$ 且分量内所有边均直连唯一电源节点 $r$（运行期若存在负载位于 $r$ 上则回退 `Tree`） | `StarPaged` → `RadialFast` → `TreeEuler` → `General` | 100k 共网星形 |
| `SingleRing`（单环） | $\mu_c = 1 \land S_c = 1 \land T_c = 0 \land \neg\text{has\_tx} \land \neg\text{has\_parallel}$ | `SingleRingFast`（#1063）→ `MeshOptimized` → `General` | 单源环网（允许挂辐射支路） |
| `Tree`（树形） | $\mu_c = 0 \land \neg\text{has\_parallel}$ 且非 `Star`（含 $V_c = 1$、单源树、多源长干线、含变压器/储能的树） | `MultiSourceLineFast`（若 $S_c \ge 2 \land \text{deg}\le 2 \land T_c=0 \land \neg\text{has\_tx}$）→ `RadialFast`（若 $S_c=1$）→ `TreeEuler`（深树启用 HLD 守卫）→ `General` | 10k/500 长干线、变压器树 |
| `MultiSource`（多电源单环/开链） | $\mu_c = 1 \land S_c \ge 2 \land T_c = 0 \land \neg\text{has\_tx} \land \neg\text{has\_parallel}$（闭合环）；且在 `Tree` 链前端同时覆盖 $\mu_c = 0 \land S_c \ge 2 \land \text{deg}\le 2 \land T_c = 0 \land \neg\text{has\_tx}$ 的断环开链（见 [multi.rs](../../../crates/mw-power/src/mesh/multi.rs)） | `MultiSourceRingFast` / `MultiSourceLineFast`（#1064）→ `MeshOptimized` → `General` | 128k 线缆方块多源环网、断环长链 |
| `Mesh`（一般网状） | 其余所有拓扑（$\mu_c \ge 2$、含平行边、环上含储能或变压器） | `MeshOptimized` → `General` | 多环网孔、双回平行线、混合储能网 |

> **命名与职责说明**：`MultiSource` 对应的 [multi.rs](../../../crates/mw-power/src/mesh/multi.rs) 首行即为 `//! 多源环和断环后的长链。`（`Line { closed: bool }` 同时处理闭合环与 `deg <= 2` 断环开链，而 `forest.rs` 仅支持单源树），因此**不宜**缩窄改名为 `MultiSourceRing`。同时，`ComponentClass` 只缓存**结构静态判定**（随 `topo_epoch` 算一次，消除嵌套结构遮蔽与每步重复扫图），各求解器 `try_solve` 只负责**动态运行期前提**（等需求 `q`、`available % q == 0`、无拥塞等），两者正交、不构成重复判据。

> **无电源分量（$S_c = 0 \land T_c = 0$）**：走常量级快速路径，不分配路由工作集，直接把所有 `TermStatus::Ok && demand > 0 && demand <= port_left` 负载本地记为 `(local_fail_rank = None, Wait::SourceShort)`，交由跨分量调和层决定是否升级为 `Wait::NoPath`（修正 #1062 对 $S_c+T_c=0$ 直接硬编码 `Wait::NoPath` 的语义错误）。

### 2.3 边界原则：删除 `K_NEAR_TREE` 近似阈值

经评审确认，**直接删除 `K_NEAR_TREE` 参数**，并立为硬原则：**拓扑分类只影响速度、绝不影响结果**。

- **正确性风险**：`FlowAllocator` 按 **BFS 跳数 + 每顶点按 `spec.links` 下标升序**决胜增广路径与 `Wait::Link(edge)`。任何针对 $\mu_c \ge 2$ 的近似弦边/环基捷径都会改变环边流量分布与平局选择，破坏逐字段等价断言，故 $K > 0$ 近似路径本就不可用。
- **未来少环网优化路径**：若后续实测确需针对少量环的网状图做进一步提速，应作为 `Mesh` 类别下的**精确求解器**（通过 `supports()` 谓词声明精确适用条件并过全字段差分校验）注册进来，而非引入近似阈值。当前 $\mu_c \ge 2$ 先通过第 3.4 节**精确等价的逆向多源残差 BFS + 逆向批量 `blocked()`** 消除 3–5 s 悬崖。

### 2.4 复杂度与增量更新

- **轻量连通标记在 `Grid` 上维护**：在 `build_topology()` 末尾（变压器能级传播完成后）按 $E_{\text{usable}}$ 运行一次 $O(V + E)$ 并查集写出 `node_comp: Vec<u32>`、`comp_epoch: Vec<u64>`、`comp_count: usize`。认证单环编辑（`cycle.is_some()` 时的 `remove_cable`/`insert_cable`/`unplug_cable_block`/`restore_cable_block`）沿用现有 $O(1)$ `mark_isolated` 路径更新孤立节点，避免重建 `Topology`（保住 `edit_p50 <= 0.075 ms`）。
- **完整分类在 `ComponentIndex` 内懒建**：按 `(grid_id, topo_epoch)` 缓存，在首次调用 `Dispatcher::dispatch_shared` 时执行一次 $O(V + E)$ 迭代 DFS，一次性生成 CSR 邻接、欧拉序区间、`CompDescriptor` 与 `ComponentClass`。**初始化阶段（连续 `set_network` + `set_terminal_nodes`）绝不触发分类，100k `Window`/`Wiring` 热路径也绝不触发分类。**

---

## 3. 统一入口与窄算法接口

### 3.1 双入口契约（零业务概念侵入 `mw-power`）

现有 `mw-machine::Plant::plan` 按**机器 ID 顺序**收集负载（而非事件驱动的 `[Running, Client, Start]` 优先级序），并依赖 `running_end <= first_new`、`common.mixed` 与 `Wait::SourceShort` 前缀证明来决定能否复用窗口（见 [collect.rs](../../../crates/mw-machine/src/plant/collect.rs)）。若将其粗暴并入一个会静默回退通用流的入口，会导致**静默算错优先级顺序**或摧毁 100k 窗口热路径。

因此 `mw_power::Dispatcher` 提供两个职责正交的纯电入口：

```rust
/// 1. 规范优先级纯电分配（调用方保证 loads 已按优先级顺序排列；仅服务内置 Flow 语义）。
///    全程仅借用 &Grid；缓存命中返回 Arc::clone，稳态零整表拷贝。
pub fn dispatch_shared<P: PageExecutor>(
    grid: &Grid,
    loads: &[LoadReq],
    loads_ver: Option<LoadsVersion>,
    cache: &mut DispatchCache,
    exec: &P,
) -> Arc<Allocation>;

/// 2. 窗口认证快速探针（供批窗口调用，如 Plant::plan）。
///    严格约束：绝不静默回退通用流、绝不构建 ComponentIndex、绝不污染 WholeCacheEntry；
///    仅在单分量且无不可用边/自环时产出 Ring 并写入 grid.cycle。
pub fn try_dispatch_window<P: PageExecutor>(
    grid: &mut Grid,
    loads: &[LoadReq],
    policy: WindowPolicy,
    exec: &P,
) -> Option<WindowDispatch>;

/// 3. 对照预言机（仅供差分测试与排障）：直跑未优化通用 Flow 参考实现。
pub fn dispatch_reference(
    grid: &Grid,
    loads: &[LoadReq],
) -> Allocation;
```

- `Grid::dispatch(&self, loads)` 与 `Grid::allocate(&self, allocator: &dyn Allocator, loads)` 保持向后兼容，只读 `&Grid` 签名不变。
- `WindowPolicy` 只包含纯电开关 `{ allow_multi_source: bool, require_uncongested_radial: bool }`；`running_end <= first_new`、`common.mixed`、`Wait::SourceShort` 前缀校验与 `ParallelStats` 统计全部留在 `mw-machine`。

### 3.2 `Allocator` trait 演进与 `OptAllocator` / `GreedyAllocator` 边界

经 #1066 拍板，生产规则经 `PR-0` 统一为 `FlowAllocator`；调度层只为内置 `FlowAllocator` 提供快路径、缓存与分量拆分。在现有 `Allocator` 上新增**不可伪造的密封返回证明** `BuiltinProof`，保留 `Grid::allocate(&dyn Allocator, ...)` 与全部 `Plant::new(grid, Box<dyn Allocator>)` 调用点兼容：

```rust
/// 外部 crate 无法构造 `BuiltinProof(())`，从编译期杜绝第三方伪造内置 Flow 跳过 `allocate()`。
#[doc(hidden)]
pub struct BuiltinProof(pub(crate) ());

pub trait Allocator: Send + Sync {
    fn allocate(&self, input: &AllocInput) -> Allocation;
    /// 仅 mw-power 内置 FlowAllocator 返回 Some；GreedyAllocator、OptAllocator 与外部实现一律返回 None。
    #[doc(hidden)]
    fn builtin_flow_proof(&self) -> Option<BuiltinProof> { None }
    /// 正交能力：跨独立 Plant 并发执行纯度（Plant::advance_networks）；保留供 OptAllocator/自定义算法使用。
    fn supports_independent_networks(&self) -> bool { false }
    // 旧的 4 个算法等价开关（supports_flow_windows / mesh / multi_source / greedy_line）在 PR-2b/2c 中收敛弃用。
}

pub fn is_builtin_flow(allocator: &dyn Allocator) -> bool {
    allocator.builtin_flow_proof().is_some()
}
```

**为何不改为“仅在 `Plant` 构造处用枚举 + 一次性弃用全部 5 个 `supports_*`”**：
1. `Grid::allocate(&self, allocator: &dyn Allocator, loads)` 本身不经过 `Plant`（被 `Grid::dispatch`、`mw-mod-power`、`mw-logistics` 等 20+ 处直接调用），仍需在 `&dyn Allocator` 上安全识别内置 `FlowAllocator`。
2. `supports_independent_networks()` 描述的是**跨网并发纯度**而非算法等价性；若一并弃用，纯函数的 `OptAllocator` 及未来自定义算法将被永久逐出 `Plant::advance_networks` 并行路径。
3. **强制隔离规则**：`!is_builtin_flow(alloc)` 的实现（含 `mw-power-opt::OptAllocator`、`GreedyAllocator`、`ReserveAll`、`Counted`）**一律绕过 `DispatchCache` 与分量拆分**，直接接收完整未拆分的 `AllocInput`（其中 `GreedyAllocator` 保留公开类型，直走通用 `solve::allocate`；`plant/reuse/tests.rs` 中的 `Counted` 迁移为在 `FlowAllocator` 上验证 `DispatchCache` 命中计数 + 单独验证 `Custom` 恒直调 `allocate()`）。

### 3.3 窄接口 `ComponentSolver` 与静态注册表

因为 `PageExecutor` 含泛型方法（`for_each<T, F>`、`join<A, B>`、`generate<T, F>`）不是对象安全的，采用**静态枚举 `SolverId` + 窄泛型接口**实现零虚表开销的算法注册表：

```rust
pub trait ComponentSolver {
    fn id(&self) -> SolverId;
    fn supports(&self, desc: &CompDescriptor) -> bool;
    /// 失败返回 None 时严禁留下任何副作用；由注册表顺序回退至下一算法。
    fn try_solve<P: PageExecutor>(
        &self,
        input: &CompSolveInput<'_>,
        exec: &P,
    ) -> Option<CompLocalOutput>;
}
```

**分量级局部契约**：所有快路径算法（`StarPaged`、`RadialFast`、`SingleRingFast`、`MultiSourceLineFast`、`MultiSourceRingFast`）必须从“整网假设”改造为“分量局部坐标系”：
- 不再假设 `req.id == slice_index`，改带 `(local_ord, req.id)`；
- 不再假设 `links.len() + 1 == spec.nodes`，使用局部节点/边下标；
- 保留 `checked_mul`、`checked_add`、`total <= i64::MAX` 溢出守卫（`loads_c.is_empty()` 亦须显式保护，防止 `(end - 1) / q` 下溢）；
- 返回分量局部结果 `CompLocalOutput`（含局部边流、局部供应耗尽序与局部失败记录），不直接写全局 `Allocation`。

### 3.4 关键求解器增强（消灭两类秒级悬崖与语义陷阱）

1. **`TreeEuler`（树求解器增强）**：
   - 保留 #1060 的欧拉序 `cut`/`crosses` 剪枝与单剩余源 `shortfall()` 一次 DFS。
   - **新增 $O(\log S_c)$ 欧拉区间活跃供应索引**：解决 `long_trunk` 10k/500 中 `for &rank in group` 对每台失败负载扫描 ~250 个剩余发电机的 $O(L \cdot S)$ 瓶颈（2.5×10⁶ 次迭代 → ~10⁵ 次，首步从 ~65–80 ms 预期降至 **~10–20 ms**）。
   - **新增自适应 HLD 守卫（`tree_diameter_est > 64` 时启用）**：消灭极端深链“一端电源、另一端万台负载”下 `Components::path` 逐跳走 4 遍导致的 $O(L \cdot V) \approx 4\times 10^8$ 次迭代（**~2.4 s** 退化悬崖）——HLD 必须**叠加**欧拉割边剪枝与 `shortfall` 缓存，不得重蹈 #1062 覆辙。
   - **平坦 `port_left` 快速路径**：仅当同节点 `port.seq` 严格递增时用 `Vec` 替代 `BTreeMap<(usize, u32), Power>`；存在同 `(node, seq)` 共享口时回退 `BTreeMap`，且**严格保留 `demand == 0` 的 `Ok` 负载先初始化 `port_left` 的历史语义**（[solve.rs](../../../crates/mw-power/src/solve.rs)）。
2. **`MeshOptimized`（网状求解器增强）**：
   - 采用 CSR 邻接、`seen_gen` 可续跑残差 BFS、`Method::Flow` 传递割集（`record_cut`/`is_dead`）。
   - **修正 #1062 延迟 `blocked()` 缺陷**：若 `last_fail.is_some()` 且**下一供应方即将修改 `flow`**，必须**先刷出** `blocked(from, fail_to)` 再施加新流，防止后续成功路径提前饱和更近边导致 `Wait::Link` 错判。
   - **新增逆向多源残差 BFS 死节点过滤**：在已提交流未变时执行一次从所有活跃供应反向的残差 BFS，标记不可达节点 epoch，避免 100×100 拥塞网状图对 9,700 台失败负载重复前向 BFS（消灭 **3–5 s** 悬崖）。
   - **新增逆向批量 `blocked(from, to_last)`**：复用 [mesh/solve.rs](../../../crates/mw-power/src/mesh/solve.rs) 逆向 BFS + 按 `spec.links` 序挑父边传播首个饱和边，将无部分推流的失败阻塞定位降为 $O(1)$ 查表。
   - **紧凑热数组**：`max_cap <= i64::MAX / 2` 时 `flow` 用 `i64`、否则自动回退 `i128`（保住 `2 * u64::MAX` 反向残差不溢出）。
3. **`Flow` 充电阶段不变式**（调度层不再实现 `Greedy` 分支，`supports_greedy_line` 从调度层移除）：
   - 负载结算后调用 `begin_charging()` 切换为 `Method::Charging`（允许多路径并行、禁止反向抵消已分配负载流）。
   - 即使 `loads_c.is_empty() && T_c > 0`，充电阶段仍须执行；同一储能可同拍先放后充；源与储能同节点（$E_c = 0$）须正常转运。

---

## 4. 调度层：缓存键、失效规则、跨分量 `Wait` 调和与线程预算

### 4.1 双层缓存归属与有界内存布局

- **`Grid` 内持有（随 `Grid` 移动/交换，天然适配 `exchange_grid`）**：
  - `grid_id: u64`（`AtomicU64` 分配，**仅用于缓存隔离，严禁写入存档、`Allocation`、`PartialEq` 或 `World::digest()`**；必须手写 `impl Clone for Grid` 分配新 `grid_id`，杜绝克隆后对称修改撞键！）
    > **为何不能用既有 `Grid::layout: Arc<()>`（`layout_token()`）替代 `grid_id`**：(1) `self.layout = Arc::new(())` 在**每次拓扑编辑**（`remove_cable`/`insert_cable`/`set_network` 等）时都会轮换，把“同网改线”和 `exchange_grid`“换入另一张网”混为一谈，且违背 #1066 第 3 条将“电网编号”与“拓扑版本”解耦的要求；(2) 现行 `#[derive(Clone)]` 让克隆网共享同一 `Arc<()>`，非拓扑编辑后即撞键；(3) `Weak<()>` 无 `Copy`/`Eq`/`Hash`，直接转指针整数会有 ABA 复用风险。
  - `topo_epoch: u64`（与既有 `layout: Arc<()>` / `layout_token()` 同步递增）
  - `state_epoch: u64`（仅在 `source_effective`/`store_effective` 或拓扑变化时递增）
  - `node_comp: Vec<u32>`、`comp_epoch: Vec<u64>`、`comp_count: usize`（**精简掉 `raw_state_epoch`**：自定义算法当前不进缓存，若将来引入显式 opt-in 缓存再补）
    > **必须保留 `comp_epoch`**：这是 #1066 第 3 条明确要求的分量版本；仅靠整网 `state_epoch`，单台发电机变出力时要么整网重算（违背局部失效），要么在 `DispatchCache` 里额外复制并每步比对全量 `O(S+B)` 终端快照。`Grid` 在修改入口已天然知道所属 `c`，维护 `comp_epoch[c]` 仅需 $O(1)$。
- **`DispatchCache` 内持有（`Send + Sync`，位于 `mw-power`，调用方如 `Plant` 持有）**：
  - **单活跃电网上限**：`grid_id` 不匹配立即整表清空，杜绝多电网/重载泄漏；不使用无界 `HashMap`。
  - **`ComponentIndex`**：按 `(grid_id, topo_epoch)` 懒建。
  - **`WholeCacheEntry`（单槽，仅缓存 `Flow` 语义）**：键为 `(grid_id, topo_epoch, state_epoch)` + `loads_key`（`Some(LoadsVersion)` 时 $O(1)$ 直比，否则直接切片 `cached.loads == loads`，**不设 `loads_hash`**——单槽下哈希在命中时白读一遍、在失配时丧失首元素短路）；值为 `Arc<Allocation>`，**绝不缓存 `Ring`**（防止跳过 `grid.cycle` 维护导致 `unplug_cable_block` 误用空负载 `Cycle::simple`）。
  - **`comp_entries: Vec<Option<CompEntry>>`（按 `comp_id` 固定槽位）**：
    - **`comp_count <= 1` 时完全跳过**，只留 `WholeCacheEntry`，消除单分量大图 2× 内存冗余。
    - 内部继续使用**分量局部边下标（`local_edge_idx: u32`）**与**分量局部负载序号（`local_ord: usize`）**，组装时回填当前的 `LoadReq.id`（零额外开销，避免边增删平移或跨分量插删负载导致错位，也为未来可能的扩展留洁净边界）。
    - **推迟跨 `topo_epoch` 分量继承**：`topo_epoch` 一变直接清空 `comp_entries`。理由：`CableMap::indexed_network` 每次重建都会按 `BlockPos` 全局重编号节点，简单的结构指纹基本命中不了未改动岛屿（平均失配 50%–100%），且现有基准从这项继承中获得的收益为 **0**。

### 4.2 有效状态门控（`source_effective` / `store_effective`）

`Flow` 调度器只观测受限于端口容量、额定输出与储能双侧饱和带的“有效值”：

```rust
fn source_effective(&self, i: usize) -> Power {
    if self.topo.source_status[i] != TermStatus::Ok { return 0; }
    let s = &self.spec.sources[i];
    self.source_available(i).min(s.max_output).min(s.port.capacity())
}

fn store_effective(&self, i: usize) -> (Power, Power) {
    if self.topo.store_status[i] != TermStatus::Ok { return (0, 0); }
    let s = &self.spec.stores[i];
    let cap = s.port.capacity();
    let held = self.stored[i];
    // 同时覆盖放电带 [0, cap] 与充电余量带 [capacity - cap, capacity]
    (held.min(cap), (s.capacity - held).min(cap))
}
```

- 在 `add_fuel`、`set_free_output`、`set_stored` 与 `advance` 中，**先检查 `status == TermStatus::Ok` 再索引 `node_comp[port.node]`**，仅当 `before != after` 时才递增 `comp_epoch[c]` 与 `state_epoch`。
- **`advance` 必须遍历全部 `Ok` 储能**（即使 `store_in == 0 && store_out == 0`），因为 `store.leak > 0` 会让满电储能自放电进入可充电带。

### 4.3 完整缓存失效规则矩阵

| 变更事件 | `grid_id` | `topo_epoch` | `state_epoch` | `comp_epoch` | `ComponentIndex` / `WholeCacheEntry` / `CompEntry` | `Plant.parallel.wiring` |
| --- | :---: | :---: | :---: | :---: | --- | :---: |
| `Grid::new` / 读档重建 | 新 ID | 0 | 0 | 全 0 | 全部冷态 | 清空 |
| `Grid::clone`（手写 `Clone`） | **新 ID** | 复制 | 复制 | 复制 | 触发新 ID 淘汰，零串扰 | N/A |
| `set_network` / `add_*` / `retire_*` / `set_*_node` | 不变 | +1 | +1 | 重置 | 清空 `Whole` 与全部 `comp_entries`（推迟跨 `topo_epoch` 继承） | 清空 |
| `remove_cable` / `insert_cable` / `unplug_cable_block` / `restore_cable_block`（**含已认证单环边**） | 不变 | **+1** | **+1** | 同步更新 | `Whole` 与 `comp_entries` 必失效（防 `link_used.len()` 错位与全局边下标平移！）；`cycle.is_some()` 时跳过 `build_topology` | 仅认证单环路径由 `Wiring` 增量发布 |
| 任意失败的拓扑修改（返回 `Err`/`false`） | 不变 | 不变 | 不变 | 不变 | 严格原子无操作 | 不变 |
| `add_fuel` / `set_free_output` / `set_stored` / `advance` | 不变 | 不变 | 有效值变则 +1 | 仅对应 `c` +1 | 未变分量保持命中；变 `c` 重算 | 不变（耗尽按窗限失效） |
| `Plant::exchange_grid` / `mem::swap` | 随 `Grid` 走 | 随 `Grid` 走 | 随 `Grid` 走 | 随 `Grid` 走 | 由 `grid_id` 隔离 | 按 `Arc<()>` 身份停放/恢复 |
| `loads` 或 `LoadsVersion` 变化 | 不变 | 不变 | 不变 | 不变 | 仅重算 `comp_loads` 变动的分量 | 按 `Plant::plan` 规则 |

> **关键设计修正**：旧草案曾设想“认证单环边编辑仅递增 `comp_epoch[c]`、不递增 `topo_epoch`”。反驳审查证实这会导致 4 类致命破坏（`WholeCacheEntry` 返回旧 `link_used.len()`、全局 `spec.links` 平移导致 CSR 越界与他分量边错位、`node_comp` 失步，且 `Cycle` 本身只存在于单分量图上无“他分量”可保）。现强制要求**所有成功的边增删都递增 `topo_epoch`**，同时保住 `cycle.is_some()` 跳过 `build_topology` 与 `Wiring` 零重建热路径。

### 4.4 精确跨分量 `Wait` 调和（$O(S \log S + L_{\text{fail}})$）

现有 [supplies.rs](../../../crates/mw-power/src/supplies.rs) 的全局语义要求：当分量 `c` 的负载在全局下标 `i` 处路由失败（本地最后失败记录为 `(local_fail_rank, local_wait)`）时，若**任何其他分量 `c' != c`** 仍存在 `global_rank > local_fail_rank`（或 `local_fail_rank == None`）的活跃供应，结果 `Wait` 必须被覆盖为 `Wait::NoPath`。这意味**即使分量 `c` 自身未变，远端分量 `c'` 多出 1 点燃料也会把 `c` 某负载的 `Wait` 从 `Link(e)` 翻转为 `NoPath`**。

因此 `CompEntry` **必须缓存调和前的局部产物**：

1. 分区前先过滤 `load.port.node >= spec.nodes` 或 `topo.load_status(load) != Ok` 为 `Wait::Status(status)`，不进入分量与调和。
2. `supply_exhausted_at` 编码为 `NeverActive`（初始有效值为 `0`，映射为 `0`）、`AtLocalLoad(local_ord)`（充电阶段耗尽**绝不写入**此表）、`StillActive`（负载阶段后仍 `> 0`，映射为 `usize::MAX`）。
3. `local_failures` **仅收集** `status == Ok && demand > 0 && demand <= port_left && need > 0` 的负载，记录 `(local_ord, Option<(global_rank, Wait)>)`；注意**若某供应方未阻塞地部分交付 `moved == have > 0`，`local_fail_rank` 保持不变**；`Star` 的耗尽位置须取供应余量 `1 -> 0` 的精确全局负载下标而非页尾。
4. 组装阶段（`comp_count <= 1` 或无失败负载时 $O(1)$ 跳过）：将所有 `local_ord` 投影回本次调用的 `current_global_idx`，按 `global_idx` 升序扫描失败负载与 `BTreeSet<(usize, usize)>`（各分量当前最大活跃 `global_rank`），每步只查看集合顶部最多 2 项，总复杂度严格为 $O(S \log S + L_{\text{fail}})$，**100% 精确等价**且兼容部分缓存命中与任意线程数。

> **关于未来是否简化为分量局部 `Wait` 的核查备忘**：#1067 评审建议在 PR-1/2 之后另开小 PR 删除跨分量调和器。需注意两点源码事实：(1) `Wait` 确实不进存档与 `World::digest()`，但**不只进 `format_wait`**，它还直接驱动桌面端准星读数 [look_factory.rs](../../../client/play/src/look_factory.rs)（`NoPath`→“没有供电”、`SourceShort`→“电力不足”、`Link(_)`→“线路过载”）；(2) 现有快路径**并未**盲写 `SourceShort`（[collect.rs](../../../crates/mw-machine/src/plant/collect.rs) 第 158–163 行遇非 `SourceShort` 即拒绝窗口并回退串行）；(3) 若将来修改该规则，必须区分“分量无任何供应（$S_c+T_c=0$）→ `Wait::NoPath`”与“本地供应耗尽 → `Wait::SourceShort`”，否则会破坏欠额线缆隔断测试（`mw-power-opt/tests/dispatch.rs` 中同 `segment_of` 但无可用路径的负载）。PR-1/2 期间严格保留调和器以兑现 #1066 第 2 条与现有金标测试。

### 4.5 机器侧 `LoadsVersion` 与无效探针抑制

- 在 `mw-power` 定义纯值类型 `#[derive(Copy, Clone, Eq, PartialEq)] pub struct LoadsVersion(pub u64);`，入口收 `Option<LoadsVersion>`，并在 `#[cfg(debug_assertions)]` 下对 `Some(ver)` 命中额外执行 `debug_assert_eq!(cached.loads, loads)` 防止漏加版本号引发静默旧值。
- **接入节奏**：因当前 `Plant::solve` 每步仍重构 `Vec<LoadReq>`，10k 条切片直接比较仅 ~20–40 µs，故 **PR-2c 中 `mw-machine` 暂传 `None`**（仅保留 API 形态供未来免重构路径与稳定负载方使用）；本阶段稳态省下的 ~1.5–2.5 ms 主要来自下述 `non_windowable` 探针抑制。
- **`Plant::parallel.non_windowable` 状态缓存**：记录 `(grid_id, topo_epoch, loads_ver)` 已被窗口探针拒绝的不可窗化状态，直到拓扑或负载态变化前直接跳过 `advance_parallel -> self.plan()`。这可立即消除 `long_trunk` 10k/500 稳态每步浪费的 **~1.5–2.5 ms**（`Summary::gather` + 必然失败的 `allocate_radial` 全量 `sort` 与万次堆分配），并同时根治 `long_trunk` 2k 4T **反慢 36%** 的根因！

### 4.6 线程预算与两级确定性并行

- **运行时桥接合规路径（顺带将 `rayon` 收回 `mw-runtime`）**：遵循 [0007-platform-and-dlc.md](../../decisions/0007-platform-and-dlc.md) 第 3 条，在 [region.rs](../../../crates/mw-runtime/src/region.rs) 中为泛型 `Par<'a>` 补充最小通用原语集合：`join`（**必须无 `grain`**）、`for_each_chunked`（固定页边界并传起始下标，内部统一 `grain = (len / (pool.current_num_threads() * 8)).max(1)`）、`generate`、`threads` 与 **`in_pool`**（外层进池一次；各原语内以 `pool.current_thread_index().is_some()` 守卫，既防漏进全局池，也避免递归 `join` 重复 `pool.install`）。将 `ModuleSet::coordinate_with_pool`（[joint.rs](../../../crates/mw-runtime/src/joint.rs)）改为传递 `Par<'_>`（同步迁移仅有的 3 个外部调用点：`apps/mw-headless/src/lib.rs`、`crates/mw-mod-machine/tests/production_overview.rs`、`crates/mw-runtime/tests/joint_pool.rs`），并顺带标弃用另外两处公开泄漏 `rayon::ThreadPool` 的旧接口（`ModuleSet::pool` 与 `Par::with_pool`）。如此 `mw-mod-power` / `mw-mod-machine` 无需依赖 `rayon` 即可零分配实现 `mw_power::PageExecutor`。
- **模式门控与桌面并行接入（`PR-4` → `PR-5`）**：
  - [profile.rs](../../../crates/mw-runtime/src/profile.rs) 第 10 行已明确 `SimMode`“只决定怎么执行”（且 `fluidfield`、`thermal`、`game_budget.rs`、`pacing.rs` 均以 `profile.sim.sharded()` 控制确定性分区并行），故 `PR-4` 先挂 `SimMode::Test` 与仓库约定完全一致；晋升至 `Stable` 后改由 `ThreadMode`/`ThreadBudget` 控制（线程数 1 自动串行并保留显式关闭开关）。
  - **`PR-4` 的分量并行必须放在 `mw-power::Dispatcher` 层**（而非仅放在 `Plant::advance_parallel` 内），这样永久挂载 3 个 `PowerClient`（`Pipes`、`FluidPipes`、`ThermalSite`）而无法进入 `Plant::advance_parallel` 的桌面端 `Workshop` 也能直接用上分量并行。
  - **在晋升 `Stable` 之前固定排入 `PR-5`（桌面 `SimPool` 接入）**：目前仅 `apps/mw-headless` 将线程池接入电网，桌面端（`client/play` `LocalWorld` + `Workshop` 串行 `tick_to`）尚未接入 `SimPool`。`PR-5` 在 `VoxelGame` 中按 `profile.sim.sharded() && budget.sim > 1` 创建 `Option<SimPool>`，将 `Par<'_>` 透传给 `Workshop`，在真实 60 Hz 桌面帧（与 `ChunkStreamer` + `wgpu` 共抢核）下校准 `PAR_COMP_THRESHOLD`，并修正 F3 面板显示 `sim > 1` 但实际只用单线程的读数。
- **两级防争用并行调度**：
  - **一级（多分量并行）**：当 `dirty_comps.len() >= 2 && total_work >= PAR_COMP_THRESHOLD` 时，按工作量降序（LPT）排列脏分量，然后采用**权重平衡递归 `exec.join`**（在 `prefix_weight ≈ total_weight / 2` 处切分），分量内部传 `SerialExecutor`。
    > **关键避坑**：**严禁**对 LPT 排序任务直接调 `exec.for_each(&mut tasks, 1, ...)`！`apps/mw-headless/src/lib.rs` 中 `Pages::grain()` 会按 `len / (threads * 8)` 计算 `with_min_len(batch)`，当 `K >= 16T` 时把最重的 `batch` 个分量强行熔合并到 Thread 0 串行执行，使 4T 加速比从 `4.0×` 坍缩到 **`1.15×`**。递归 `join` 直接映射到 `rayon::join`，完全绕开 `grain()` 合并。
  - **二级（单大分量页级并行）**：仅当存在单一重型脏分量（如 100k `Star` 或 `Ring` 证书发布）时，把 `exec` 传递给分量内页级算法。
  - **单分量诚实预期**：单分量拥塞树/网状（如 `long_trunk` 10k/500）在分量级并行下的理论加速比上限为 **`1.00×`**，多线程收益主要来自多分量子图与星/环页级并行。
- **确定性证明**：各分量仅写入互不重叠的 `CompLocalOutput`；求解阶段零锁、零原子操作、零 `HashMap`/`RandomState` 迭代；`grid_id` 永不进入结果或排序；最终按 `(comp_id, local_ord)` 升序组装并执行确定性 `WaitReconciler` 扫描 → `Allocation` 与 `World::digest()` 与线程数（1/2/4/8）严格无关。

---

## 5. 演进路径、PR 切分、回退点与万台级验收数字

### 5.1 九个可独立合并与回退的 PR（`PR-0 → PR-1a..PR-3 → PR-4 → PR-5`）

| 步骤 | 范围与主要文件 | 独立回退点 | 关键验收（目标门控） |
| --- | --- | --- | --- |
| **Step 0**（已合入 `e071d06`） | #1060 分量/树剪枝/稠密 `Plant::solve` + #1063 单源环 + #1064 线缆方块/多源环 | — | 实测基线：10k/500 稳态 9.8 ms / 首步 55 ms（#1066 记录） |
| **PR-0**（统一使用 `Flow` 规则，前置独立 PR） | 将桌面 `crates/mw-mod-machine/src/workshop.rs` 与 `crates/mw-mod-power/src/blocks.rs` 切到 `FlowAllocator`；**保留 `GreedyAllocator` 公开类型走通用 `solve::allocate`**；更新 `docs/design/power/README.md` 与 `docs/design/power/grid-transmission.md`；处理 `crates/mw-mod-power/tests/migration.rs` 中写死 `Legacy=Greedy` 处 | 单 PR revert（零存档格式改动） | PR 附并联/对向/环网三类对照表；补一项桌面拥塞网状图耗时回归检查；既有线性夹具与无头摘要零退化 |
| **PR-1a**（调度与缓存骨架，串行） | `Grid` 版本号（手写 `Clone`、`topo_epoch`、`state_epoch`、`comp_epoch`）、`node_comp`、懒建 `ComponentIndex`、`Dispatcher`/`DispatchCache`（`Arc<Allocation>`、局部序号缓存、`topo_epoch` 变即清空 `comp_entries`、$O(S \log S + L_{\text{fail}})$ 调和），**封装未改动的 #1060 `Flow` 求解器**并暂保留旧 `mesh_dispatch` 短路 | 单 PR revert，或运行时 `DispatchPolicy::Legacy` | 10k/500 不退化（首步 ≤ 55 ms / 稳态 ≤ 9.8 ms）；全字段差分一致 |
| **PR-1b**（`TreeEuler` 提速） | `TreeEuler` $O(\log S)$ 欧拉区间活跃供应索引与平坦 `port_left` 快速路径（严格保留 `demand == 0` 端口初始化） | revert PR-1b（不影响调度骨架） | 10k/500 首步纯求解 ≤ 20–30 ms；全字段差分一致 |
| **PR-2a**（星形与辐射注册） | 将 `Star`、`Radial` 改造为分量局部并注册入 `SolverRegistry`（纯 `mw-power`，串行，仅 `Flow`） | 注销 2 条注册项 / revert PR-2a | 10k 星形冷 ≤ 1.5 ms、温 ≤ 0.2 ms；100k 基线零退化 |
| **PR-2b**（环网与多源注册） | 将 `SingleRing`（#1063）、`MultiSource`（#1064）改造为分量局部并注册；新增 `try_dispatch_window`；保住 `cycle.is_some()` 认证编辑旁路；移除 `Grid::allocate` 分散短路与调度层 `supports_greedy_line` 路径 | revert PR-2b（不影响 `Star`/`Radial`/`Tree`） | 10k 单环/多源冷 ≤ 2.0 / 4.0 ms；安全拆接 P50 ≤ 0.5 / 0.6 ms；128k 方块编辑零退化 |
| **PR-2c**（`Plant` 接线收口） | 新增 `plant/dispatch.rs` 接 `non_windowable` 探针抑制（暂传 `LoadsVersion` 为 `None`）；built-in 迁离 `plant/reuse.rs`；引入不可伪造 `BuiltinProof` 收窄 4 个算法等价开关（保留 `supports_independent_networks`）；**桌面经由 `Plant::advance_to` 自动走串行新调度** | revert PR-2c（纯 `mw-machine` 适配） | 10k/500 稳态降至 **≤ 7.5 ms**；`long_trunk` 2k 4T 退化消除（4T ≤ 1.10× 1T）；`reuse/tests.rs` 迁移通过 |
| **PR-3**（网状与深树强化） | `MeshSolver` 接入 CSR、`seen_gen` 可续跑 BFS、修正延迟 `blocked()`、逆向残差 BFS 死节点过滤、逆向批量 `blocked()`、`i64`/`u32` 紧凑数组；`TreeEuler` 增加直径 >64 自适应 HLD 守卫 | 将 `Mesh` 注册项切回 `GeneralFlow` | 10k 网状提速 **≥ 3×**（稀疏 ≤ 40 ms / 百乘百 ≤ 100 ms）；极端深链 < 50 ms（消灭 2.4 s 悬崖） |
| **PR-4**（`Dispatcher` 层两级并行与收口 `rayon`） | `mw-runtime::Par` 增最小通用原语与 `in_pool`、`coordinate_with_pool` 改传 `Par<'_>`、`ParExecutor` 桥接、在 **`mw-power::Dispatcher` 层**做权重平衡递归 `join` 两级并行（惠及带 `PowerClient` 的桌面 `Workshop`）、`SimMode::Test` 先行门控、登记 `mw-bench` | 切回 `WorldProfile::stable()` / `SerialExecutor`（零存档影响） | 32 分量混合 10k：4T **≥ 2.5×**、8T **≥ 3.5×**；1/2/4/8T 摘要一致 |
| **PR-5**（桌面 `SimPool` 接入，晋升 `Stable` 之前） | 在 `VoxelGame` 按 `profile.sim.sharded() && budget.sim > 1` 创建 `Option<SimPool>`，将 `Par<'_>` 透传给 `Workshop`；修正 F3 面板显示 `sim > 1` 但实际单线程的读数 | 关闭 `SimPool` 回退 `Par::serial()` | 在真实 60 Hz 桌面帧（含 `ChunkStreamer` + `wgpu` 争抢）下校准 `PAR_COMP_THRESHOLD`；F3 读数与实际线程数一致 |

### 5.2 万台级验收数字矩阵（Linux x86_64 `--release`，明确区分“实测基线”与“目标门控”）

为防止只测全供理想场景掩盖 28×–100× 拥塞悬崖，验收包含 **5 种单拓扑 + 1 种混合多分量子图** 共 6 个万台级基准，以及 `PR-0`/`PR-5` 两项桌面专项门控。**下表中标注“未测”的 10k 项为预期目标门控（非已测基线），须在对应 PR 中补测归档至 `docs/reports/`：**

| 基准场景（万台级 / 桌面专项） | 实测基线（当前 `main`） | 目标：首步冷态（1T） | 目标：稳态命中（1T） | 目标：边界/编辑/拥塞态 | 目标：多线程门控（1/2/4/8T） | 落地 PR |
| --- | --- | ---: | ---: | ---: | --- | --- |
| 0. 桌面拥塞网状图（`Workshop` 切 `Flow` 回归） | **未测**（待 `PR-0` 补基线） | 与 `PR-0` 前 `Greedy` 对照记录 | ≤ **0.2 ms**（PR-2c 命中后） | 拥塞网状图无帧率突刺回归；附三类规则对照表 | — | PR-0 / 2c |
| 1. 树形/长干线（10k/500，拥塞 ~7.5% 获电） | #1066 记录：冷 **55 ms** / 稳 **9.8 ms**（2k 归档见 `long-trunk-1049.md`） | ≤ **55 ms** 端到端（PR-1b 纯 ≤ 20–30 ms） | ≤ **9.8 ms** 端到端（PR-2c ≤ **7.5 ms**；纯命中 ≤ **0.2 ms**） | 边界 ≤ **15 ms**；断接恢复 ≤ **15 ms** | 单分量 4T ≤ **1.10×** 1T；摘要一致 | PR-1a/1b / 2c / 4 |
| 2. 星形（10k，1 源 100 支路；100%/75%/拥塞） | 10k **未测**（100k 温 0.133 ms @ 8T） | ≤ **1.5 ms** | ≤ **0.2 ms** | 单支路拥塞回退 ≤ **5.0 ms** | 4T 冷 ≤ **0.8 ms**；100k 温 ≤ **0.14 ms** @ 8T | PR-2a / 2c / 4 |
| 3. 单环（10k 节点，1 源；100%/75%/拥塞） | 10k **未测**（100k 拆接 0.244 ms @ 8T） | ≤ **2.0 ms** | ≤ **0.2 ms** | 安全拆接 ≤ **0.5 ms**（1T）；拥塞回退 ≤ **25 ms** | 4T 安全拆接 ≤ **0.25 ms**；100k ≤ **0.25 ms** @ 8T | PR-2b / 3 / 4 |
| 4. 多电源线/环（10k，20–100 源；100%/75%/耗尽） | 10k **未测**（128k 方块 0.311 ms @ 8T） | ≤ **4.0 ms** | ≤ **0.2 ms** | 安全拆块 ≤ **0.6 ms**（1T）；燃料耗尽重算 ≤ **8.0 ms** | 4T 安全拆块 ≤ **0.30 ms**；128k ≤ **0.32 ms** @ 8T | PR-2b / 2c / 4 |
| 5. 一般网状（10k，100×100 多环+平行边，75% 拥塞） | **未测**（待 PR-1a 补基线） | PR-1a/2 零退化；PR-3 **≥ 3×**（稀疏 ≤ **40 ms** / 稠密 ≤ **100 ms**） | ≤ **0.2 ms** | 供应变动重算同冷态上限 | 单分量 4T ≤ **1.10×** 1T；摘要一致 | PR-1a / 3 / 4 |
| 6. 混合多分量子图（32 分量 × ~312 台：4 类各 8） | **未测**（待 PR-1a 补基线） | PR-3 ≤ **25 ms**（1T） | ≤ **0.3 ms** | **1/32 脏分量 ≤ 1.5× 单分量耗时**（验证局部失效） | 冷态 32 分量：**4T ≥ 2.5×**，**8T ≥ 3.5×**；摘要一致 | PR-1a / 3 / 4 |
| 7. 桌面 60 Hz 帧校准（`VoxelGame` + `SimPool`） | **未测**（待 `PR-5` 实测） | — | — | 争抢 `ChunkStreamer` + `wgpu` 下校准 `PAR_COMP_THRESHOLD` | F3 线程读数与实际运行一致；达标后方可晋升 `Stable` | PR-5 |

---

## 6. 测试与基准契约

遵循 [testing.md](../../standards/testing.md)、[threading.md](../../standards/threading.md)、[performance.md](../../standards/performance.md) 与 [checklist.md](../../standards/checklist.md)：

1. **全字段差分预言机**：每种 `SolverId` 与 `Dispatcher::dispatch_reference`（未优化通用 `Flow`）在随机图与对抗图上逐字段断言 `Allocation` 相等（**强制断言 `LoadResult.wait`**，不得只比 `granted`），必测：合法/失配变压器、欠额线缆、自环、零容量可用边、共享端口与 `demand == 0` 端口初始化、跨分量 `Wait::NoPath` 时序翻转、`u64::MAX`/`i64::MAX` 边界、延迟 `blocked()` 后续流修改反例。
2. **独立解析检查点**：不依赖双执行器互比，对星形排序公式、环网前缀和边流与能量守恒（`delivered + remaining_fuel + stored == initial`）做独立手推断言。
3. **缓存失效专项矩阵**：覆盖第 4.3 节全部行——`source_effective` 边界、`store_effective` 充放电双带、`store.leak > 0` 零流自放电、`Grid::clone` 对称单改不撞键、`exchange_grid` 互换、失败编辑原子性、`topo_epoch` 变更完整清空 `comp_entries` 且零脏命中、32 分量仅 1 脏分量隔离、洁净分量被远端补燃翻转 `Wait::NoPath`、`OptAllocator`/`GreedyAllocator`/`Custom` 绕过缓存、`LoadsVersion(Some)` 与 `None`（动态 `PowerClient`）。
4. **线程数无关与运行时五类必测**：`1, 2, 4, 8` 线程（**按报告惯例交替顺序执行消除热漂移**）摘要与 `Allocation` 完全一致（含中拍拆线 `two_pages_and_a_mid_tick_disconnect_match_serial`）；分段推进一致性（整段 vs 50 ms vs 固定种子随机切段）；冷新 `Grid` 存档/读档往返与休眠域原样保留；命令幂等；关闭 `base:power`/`base:block_power` 模块后底座仍可正常运行与存读档。
5. **防刷榜基准规范**：每类拓扑须同时输出 100% 满供、75%/~10% 拥塞、燃料/储能边界翻越、以及安全/破环线缆编辑结果，并区分纯 `Dispatcher` 微基准与 `World::advance` 端到端 P50/P95/P99，登记入 `mw-bench`（后续实测报告按 `docs/reports/<topic>-1066.md` 命名归档）。

---

## 7. 模块边界与文件拆分预算

### 7.1 依赖方向红线（对齐 `tools/check_structure.py` 与 `foundation_rules.py`）

| 包 | 允许依赖 | 职责与禁区 |
| --- | --- | --- |
| `mw-power` | `set()`（零依赖） | `#![forbid(unsafe_code)]`，无 `rayon`/线程/时钟/IO；持有 `Grid` 版本号、`ComponentIndex`、`DispatchCache`、`Dispatcher`、`SolverRegistry`、`WaitReconciler`、`PageExecutor` |
| `mw-power-opt` | `mw-power` | 外部自定义 `Allocator`，始终绕过 `DispatchCache` 与分量拆分 |
| `mw-machine` | 既有白名单（无 `rayon`） | 持有不透明 `mw_power::DispatchCache`，传纯值 `LoadsVersion(u64)` 与 `WindowPolicy`，保留 `Window`/`Wiring`/`ParallelStats` 与 `running_end <= first_new` 证明 |
| `mw-mod-power` / `mw-mod-machine` | 既有白名单（无 `rayon`） | 零分配桥接 `mw_runtime::Par` → `mw_power::PageExecutor` |
| `mw-runtime` | 既有白名单（含 `rayon`） | 仅增加泛型非业务 `Par` 原语并在 `coordinate_with_pool` 暴露，零工厂语义 |

### 7.2 单文件 300 行 / 24 KiB 拆分预算

当前 [grid.rs](../../../crates/mw-power/src/grid.rs)（263 行）、[plant.rs](../../../crates/mw-machine/src/plant.rs)（296 行）、[parallel.rs](../../../crates/mw-machine/src/plant/parallel.rs)（295 行）已逼近 `check_structure.py` 的 300 行上限，禁止直接堆砌代码。实施时按以下子模块切分，单文件控制在 250 行以内：

- `crates/mw-power/src/grid/{mod.rs, slot.rs, state.rs}`（`state.rs` 承载版本号、`clone` 与 `effective` 门控）
- `crates/mw-power/src/dispatch/{mod.rs, component.rs, classify.rs, cache.rs, reconcile.rs, solver.rs}`
- `crates/mw-machine/src/plant/dispatch.rs`（收敛 `LoadsVersion`、`non_windowable` 与 `DispatchCache` 调用，替换 `plant/reuse.rs` 的内置分支）

---

## 8. 设计反驳与修订记录

本草案在定稿前经过 5 维度（语义与平局决胜、缓存失效与状态泄漏、性能与复杂度、模块边界与门禁、演进与确定性）对抗审查，关键反驳与定稿修订如下：

| 维度 | 核心反驳发现 | 严重度 | 已落地的修订 |
| --- | --- | :---: | --- |
| 语义 | `Mesh` 延迟 `blocked()` 在后续供应修改流后会错判 `Wait::Link` | FATAL | 新增“下一供应修改流前先刷出 `blocked()`”（第 3.4 节） |
| 语义 | 跨分量 `Wait::NoPath` 受初始为 0、非路由失败、无电源分量、部分未阻塞交付及 `Star` 页尾耗尽影响 | FATAL | 严格编码 `NeverActive/AtLocalLoad/StillActive`、排除非路由失败、无电源记 `SourceShort`（第 4.4 节） |
| 语义 | `Greedy` 充电误切为 `Method::Charging`、多源 `Greedy` 误取净流 | FATAL | 充电保持 `Greedy`；多源 `Greedy` 输出 `forward + back` 且禁产 `Ring`（第 3.4 节） |
| 语义 | `Star`/环网现有快路径假设整网 `req.id == index` 且 `mark_isolated` 破坏多分量 `segment_of` | FATAL | 全部快路径改分量局部坐标；`Ring`/`cycle` 仅在单分量无不可用边/自环时产出（第 3.1/3.3 节） |
| 缓存 | 认证边 `remove_cable`/`unplug_cable_block` 不递增 `topo_epoch` 会导致 `Whole` 错长、全局边下标平移越界 | FATAL | 所有成功边增删一律递增 `topo_epoch`，仅用 `cycle.is_some()` 跳过 `build_topology`（第 4.3 节） |
| 缓存 | `CompEntry` 存全局负载下标会导致插入后错位；无界 `HashMap` 泄漏 GB 级内存 | FATAL | 改用 `local_ord` + `local_edge_idx` 与固定槽 `Vec<Option<CompEntry>>`，单分量跳过 `CompEntry`（第 4.1 节） |
| 缓存 | `store_effective` 仅判放电带漏掉充电余量带与 `store.leak > 0`；`Grid::derive(Clone)` 撞 `grid_id` | FATAL | 双带有效值函数、`advance` 全量检漏、手写 `impl Clone for Grid` 发新 ID（第 4.1/4.2 节） |
| 缓存 | `node_comp` 若衍生自 `segment_of` 会错分变压器；越界负载/退役终端会 panic | FATAL | 改为按 `link_usable` 构建并前置 `status == Ok` / 越界检查（第 2.1/4.2 节） |
| 性能 | 100k `WholeCacheEntry` 复制会摧毁 0.129–0.311 ms 窗口基线；`loads_hash` 对单槽为负优化 | FATAL | 窗口探针绝不触碰 `WholeCacheEntry`/`ComponentIndex`；移除 `loads_hash` 并改返回 `Arc<Allocation>`（第 3.1/4.1 节） |
| 性能 | `Pages::grain()` 把 LPT 最重分量熔并到 Thread 0（4T 从 4.0× 跌至 1.15×） | FATAL | 改为权重平衡递归 `exec.join` 调度（第 4.6 节） |
| 性能 | 10k/500 存在 $O(L \cdot S)$ 扫描与深树 2.4 s $O(L \cdot V)$ 悬崖；100×100 网状存在 3–5 s BFS 悬崖 | FATAL | 树加 $O(\log S)$ 欧拉区间索引 + 自适应 HLD；网状加逆向残差 BFS 过滤与批量 `blocked()`（第 3.4 节） |
| 边界/演进 | `Plant::plan` 依赖机器序窗口证明；`mw_runtime::Par` 缺 `join`/分块原语；旧 PR-2 过胖难回退 | FATAL | 拆双入口、扩展通用 `Par`（待拍板）、细拆为 7 个独立 PR、`non_windowable` 抑制无效探针（第 3.1/4.6/5.1 节） |
| 评审轮 #1067 | `builtin_method()` 可被第三方伪造；`PR-1` 混杂骨架与树算法；5.2 节混排实测与目标；0.1 节混淆 `dense-plant-939.md` 与 `grid-read-943.md`；`raw_state_epoch` 冗余；`K_NEAR_TREE` 多余 | HIGH | 改用不可伪造 `BuiltinProof` 返回证明并保留 `supports_independent_networks`；拆 `PR-1a`/`PR-1b`；5.2 节拆列实测基线与目标门控；修正 0.1 节报告引用；删除 `raw_state_epoch` 与 `K_NEAR_TREE`；`Par` 增 `in_pool` 与无 `grain` `join`（第 0.1/2.3/3.2/4.1/4.6/5.1 节） |
| 拍板同步 #1066 | 桌面 `workshop.rs` / `blocks.rs` 与无头 `Flow` 规则分裂；`PR-4` 并行需惠及带 `PowerClient` 的桌面端；`CableMap::indexed_network` 全局重编号使跨 `topo_epoch` 继承命中率近 0 | HIGH | 新增前置 `PR-0` 统一生产规则为 `Flow` 并移出调度层 `Greedy`/`supports_greedy_line` 分支；`PR-4` 并行下沉至 `Dispatcher` 层并新增 `PR-5` 桌面 `SimPool` 接入（置于 `Stable` 之前）；推迟跨 `topo_epoch` 分量继承，改 `topo_epoch` 变即清空（第 3.2/3.4/4.1/4.3/4.6/5.1/5.2/9 节） |

---

## 9. 已拍板结论与后续待确认事项

### 9.1 已拍板结论（维护者确认）

1. **统一使用 `Flow` 规则（新增 `PR-0`）**：前置独立 PR 将桌面 `workshop.rs` 与 `blocks.rs` 切到 `FlowAllocator`；保留 `GreedyAllocator` 公开类型走通用 `solve::allocate`；PR 附并联/对向/环网三类对照表、更新 `docs/design/power/README.md` 与 `docs/design/power/grid-transmission.md`、补桌面拥塞网状图耗时回归检查并处理 `migration.rs` 中 `Legacy=Greedy`；调度层求解器与缓存只实现 `Flow` 语义并删去 `supports_greedy_line` 路径。
2. **PR 顺序与桌面 `SimPool` 接入（`PR-0 → PR-1a..PR-3 → PR-4 → PR-5`）**：`PR-1a` 到 `PR-3` 完成后桌面经由 `Plant::advance_to` 自动走串行新调度；`PR-4` 的分量并行放在 `mw-power::Dispatcher` 层（惠及带 `PowerClient` 的桌面 `Workshop`）；新增 `PR-5` 排在晋升 `Stable` 之前，在 `VoxelGame` 按 `sharded && sim > 1` 创建 `Option<SimPool>`、透传 `Par<'_>` 给 `Workshop`、在真实 60 Hz 桌面帧下校准 `PAR_COMP_THRESHOLD` 并修正 F3 面板线程读数。
3. **推迟跨 `topo_epoch` 分量缓存继承**：删除结构指纹继承逻辑；`CompEntry` 继续使用 `local_edge_idx` 与 `local_ord` 并在组装时回填 `LoadReq.id`，`topo_epoch` 一变直接清空 `comp_entries`。
4. **首轮评审共识**：删除 `K_NEAR_TREE`、删除 `raw_state_epoch`、采用 `Arc<Allocation>`、拆分为 `PR-1a`/`PR-1b`、`BuiltinProof` 密封内置识别、`mw-machine` 暂缓接入 `LoadsVersion`、`Par` 最小扩展并收回 `rayon`。

### 9.2 实现期小项确认（不阻塞 `PR-0` / `PR-1a` 启动）

1. **跨分量 `Wait::NoPath` 后续是否单开语义 PR 改为分量局部 `Wait`**：`PR-1a`–`PR-2c` 期间确定保留（兑现 #1066 第 2 条与金标测试）；待 `PR-2c` 合入后，再决定是否单开小 PR 调整参考实现并删除调和器（若调整，须区分 $S_c + T_c = 0 \to$ `Wait::NoPath` 与本地耗尽 `Wait::SourceShort`，保住 `mw-power-opt/tests/dispatch.rs` 与准星文案）。
2. **`mw-runtime` 收口 `rayon` 公开接口范围**：`PR-4` 迁移 `coordinate_with_pool` 的 3 个外部调用点时，是否一并移除/标弃用另外两处公开泄漏 `rayon::ThreadPool` 的旧接口（`ModuleSet::pool` 与 `Par::with_pool`，各自仅剩 1 处测试调用）？
