# 工业模拟设计

工业工厂玩法包的模拟规则与验收口径（定位见[决策 0007](../../decisions/0007-platform-and-dlc.md)）。已采用的结论在 [docs/decisions](../../decisions/)，这里放展开的设计与草案。

| 文档 | 内容 |
| --- | --- |
| [industrial-simulation-rfc.md](industrial-simulation-rfc.md) | RFC 0001：M0 订单回放、验收约定与后续设计（草案 v0.2） |
| [production-networks.md](production-networks.md) | 独立生产网络的离线跳算、十万台机器共网并行和验收设计（#933 草案） |
| [factory-orders.md](factory-orders.md) | M1 单线工厂规则与验收，对应 `mw-machine::orders` |
| [automation-components.md](automation-components.md) | 从单机到联网制作的验收提案，配套[决策 0005](../../decisions/0005-sandbox.md) |
| [region-workers.md](region-workers.md) | 世界模拟按区域子树多线程：分区、跨界两阶段更新、确定性、线程预算与基准 |
| [background-factory.md](background-factory.md) | 单机工厂按固定节拍在后台推进：所有权移交、结清、画面快照、分步与验收 |
| [power-dispatch-architecture.md](power-dispatch-architecture.md) | 配电统一调度架构：按拓扑选算法、缓存失效、跨分量调和、线程预算与演进路径（#1066 草案） |
| [power-steady-flow.md](power-steady-flow.md) | 大电网先判定谁有电、再一次算出流量：依据、启用条件、停电原因的差别与实测 |
