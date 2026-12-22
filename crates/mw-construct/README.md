# mw-construct

大蓝图的分帧建造队列。巨构一键搭建和指挥台的工程单位共用。

- `plan`：把 `mw_structure::Blueprint` 摆到世界里，得到按层从下往上、层内按区块分组的逐格清单。
- `Queue::advance`：直接铺放（创造模式），每次最多看 `budget` 格，一帧的开销与蓝图大小无关。
- `Queue::claim` / `finish` / `release`：单位领料、到场放置、退料（生存模式）。
- `encode` / `decode`：方块按名称存盘，已领未放的批次一并保留。

宿主实现两个接口：`Site`（读写世界；未载入返回 `None`）和 `Supply`（按方块扣料）。
本包不读输入、不画画面、不推进时间。
