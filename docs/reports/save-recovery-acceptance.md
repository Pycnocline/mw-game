# 存档异常场景验收

对应 #1781 的六个场景，依据提交 `22db51f` 之上的改动。下表列出每个场景的自动化测试和还没覆盖的部分。测试随 CI 运行，故障注入用 `FaultIo` 或直接中断服务，没有在真实硬件上断电。

| 场景 | 测试 | 结论与限制 |
| --- | --- | --- |
| 1 · 自动保存中强制结束进程 | [`background_crash`](../../crates/mw-save/tests/background_crash.rs)、[`generations`](../../crates/mw-save/tests/generations.rs) | 写盘线程在每个 I/O 操作处崩溃、撕裂写，读档只得到完整的上一代或新一代 |
| 2 · 更新版本后读旧档 | [`refuse_newer`](../../crates/mw-save/tests/refuse_newer.rs)、[`generations_guard`](../../crates/mw-save/tests/generations_guard.rs)、[`container_upgrade`](../../client/play/tests/container_upgrade.rs) | 版本过新明确拒绝，文件不变。正式版前不保旧档兼容，不写迁移 |
| 3 · 停用玩法包再启用 | [`pack_persistence`](../../crates/mw-runtime/tests/pack_persistence.rs)、[`paged_save`](../../crates/mw-runtime/tests/paged_save.rs) | 停用期间重存，整域与分页域都原样保留 |
| 4 · 跨维度运输途中保存 | [`contract`](../../crates/mw-mod-gates/tests/contract.rs)、[`dimensions`](../../client/play/tests/dimensions.rs) | 门链路的在途货物读档后只归属一处。桌面版还没有接入跨维运输，只验证到接线模块；维度与玩家的同代提交由 `dimensions` 验证 |
| 5 · 多人取货时服务器中断 | [`live_chests_two_players`](../../network/tests/live_chests_two_players.rs)、[`live_chests_replay`](../../network/tests/live_chests_replay.rs) | 两人取同一箱后中断，重启两次并重发原号，背包与箱子合计不变、回执一致 |
| 6 · 最新一代损坏 | [`save_recovery`](../../client/play/tests/save_recovery.rs)、[`generations`](../../crates/mw-save/tests/generations.rs) | 单机回退到上一完整代并提示。独立服务端不自动回退，发现任何一代不完整就拒绝启动，需人工处理 |

场景 6 里独立服务端的做法是现有行为（`ambiguous save generation`）：联机还有交接日志，带着旧世界代自动续跑可能与日志对不上。要改成自动回退，需先定日志与回退代的核对规则。
