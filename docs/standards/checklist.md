# 模块接入自查清单

[决策 0006 · 提案待确认](../decisions/0006-foundation.md) · 提交底座或 `mw-mod-*` 接线模块 PR 前逐项核对。

## 1. 分层与依赖（[标准 1](module.md) · [标准 11](extensibility.md)）
- [ ] 新包命名符合 `mw-mod-<线>`，仅依赖 `mw-runtime`、本线规则库及依赖表允许的外部库。
- [ ] 规则库源码无 `std::thread::spawn`、`Instant::now`、`SystemTime::now`，且未反向依赖底座或接线模块。
- [ ] 接线模块之间无直接依赖；关闭本模块后基础模块集仍可建局、推进与存读档。
- [ ] 已同步更新 `ARCHITECTURE.md`、`CONTRIBUTING.md` 依赖表与 `tools/check_structure.py`。

## 2. 时钟、标识与状态（[标准 2](time.md) · [标准 3](ids.md) · [标准 4](state.md)）
- [ ] 业务规则仅使用底座传入的 `u64` 整数游戏毫秒，支持 `Wake::Idle` / `Wake::At` 且无步长向上取整。
- [ ] 所有内容标识符合 `命名空间:路径` 约定，冻结期映射为稠密 `Handle`，存档只写稳定名称或名称表。
- [ ] 每份可变状态由单一系统独占，跨模块流转有显式校验和原子提交。

## 3. 事件、命令、快照与存档（[标准 5](events.md) · [标准 6](commands.md) · [标准 7](snapshots.md) · [标准 8](persistence.md)）
- [ ] 外部输入均经带幂等编号与预期修订号的命令进入，重发不重复扣料，同号异负载拒绝。
- [ ] 阶段事件无线程竞争依赖；仅状态改变时标脏递增修订号并更新只读快照。
- [ ] 存档域带独立版本号，接入 `mw-migrate`；读到未来版本拒绝，未知/停用模块域原样保留。

## 4. 并发、性能、测试与代码规范（[标准 9](threading.md) · [标准 10](performance.md) · [标准 12](testing.md)）
- [ ] 读写集与 `after` 声明完整，通过调度冲突/成环检查与共享线程池约束。
- [ ] 稳态路径无整份克隆与每步字符串查表；已在 `mw-bench` 登记基准并附前后数据。
- [ ] 已覆盖五类必测项（分段一致、线程无关、存档往返、命令幂等、关闭模块）与独立边界核对。
- [ ] 每个手写源文件 ≤ 300 行、≤ 24 KiB；新包启用 `#![warn(missing_docs)]` 或 `#![deny(missing_docs)]`，所有公开项带 `///`，文件顶部带 `//!`，通过 `check_structure.py` 与 `check_names.py`。
