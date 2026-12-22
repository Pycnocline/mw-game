# 底座设计索引

[全部文档](../../README.md) · [运行内核](../../decisions/0006-foundation.md) · [底座与玩法包](../../decisions/0007-platform-and-dlc.md)

## 存档和物品归属

- [玩家检查点与工厂库存怎样一起恢复](storage-checkpoints.md)（#1238、#1239、#1240 提案）
- [存档管线与后台写盘](save-pipeline.md)
- [存档升级与生成器版本](save-upgrade-and-worldgen-versions.md)
- [世界管理、滚动备份与恢复](world-management-and-recovery.md)
- [容器物品数据](container-item-data.md)
- [畜牧包迁移：多畜栏扩版](husbandry-pens-v2.md)

## 宿主、命令与联机

- [单机与联机宿主](simulation-hosts.md) · [双宿主回放](pack-host-replay.md)
- [领域操作契约与交接日志](actions-contract.md) · [联合命令预检](joint-command-preflight.md) · [工厂域：窗口命令与箱子存取走日志](factory-domain.md) · [按刻输入日志](tick-input-log.md)
- [联机闭环](online-loop.md) · [长连接与会话](quic-session.md)
- [回执缓存](session-receipt-quota.md) · [生物同步授权](actor-sync-authorization.md)

## 世界和客户端

- [多维度](dimensions.md) · [按需地形](on-demand-terrain.md) · [时间与天气](world-time-and-weather.md)
- [玩法包清单](gameplay-pack-manifest.md) · [生物生命周期](mobs-lifecycle.md) · [地图与领地](map-survey-claims-boundary.md)
- [输入与可达性](input-and-accessibility.md) · [本地化](localization.md) · [音频](audio-channels-and-cues.md)
- [日志与崩溃诊断](logging-and-crash-diagnostics.md) · [引擎调试器](engine-debugger.md)

## 实验与前沿技术

- [前沿技术实验版](tech-lab.md)
- [光影各档的帧时间预算](frame-budget.md)
- [显卡体素网格](voxel-grid.md)

## 网络与电力

- [会呼吸的网络：分区、算力与借用](breathing-network.md)（[决策 0009](../../decisions/0009-breathing-network.md)）
- [通用机柜与服务器](rack.md)
