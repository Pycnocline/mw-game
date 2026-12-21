# endgame-cls-quest-later 分片

终局任务章与它的 12 项任务（观察 2、制作 4、放置 2、抵达 1、交付 3），共 13 项。阶段为首版之后（later）。规则见 `mw_endgame::endgame_cls_quest_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `tier` | 无档位，不写 |
| `provisional` | 全部为 false：说明列没有“暂定”“提议” |
| `fields.class` | `quest_chapter` 或 `quest` |
| `fields.order` / `order_enforced` / `count` | 章里 12 项任务的建议顺序；不强制顺序；共 12 项 |
| `fields.objective` | 目标类型：`observe`、`craft`、`place`、`arrive`、`deliver` |
| `fields.condition` | 完成条件的标签，说明列原意见下表 |
| `fields.hold_ms` | “点燃恒星核心”要求核心持续点着 600,000 毫秒（10 分钟） |
| `fields.layers` | “储能塔扩到四层”要求塔内同时装有 4 层 |
| `fields.consumes_items` / `once` | 任务只判定事件，不收缴物品；每项只完成一次 |
| `fields.index` / `last_of_endgame` | 在章内的序号；原初合金订单是终局最后一项 |

| 任务 | 目标类型 | 条件（说明列） | 对应代码 |
| --- | --- | --- | --- |
| `first_sample` | 抵达 | 到访一个区域并取芯 | `Event::SampleCored` |
| `first_resolve` | 交付 | 解析炉完成一批并取走产物 | `Event::ResolveTaken` |
| `ignite` | 放置 | 核心点着并保持 10 分钟 | `Book::observe_core` |
| `first_hot_ingot` | 制作 | 熔炼舱产出一块星熔合金锭 | `Event::HotIngotMade` |
| `first_plasma` | 制作 | 等离子舱出流 | `Event::PlasmaMade` |
| `first_catalyst` | 交付 | 催化熔炉完成一批 | `Event::CatalystBatchDone` |
| `first_regen` | 观察 | 看到残液还原为催化液 | `Event::ResidueRegenerated` |
| `vault_layers` | 放置 | 塔内同时装有四层 | `Book::observe_tower` |
| `first_particle` | 制作 | 收集器或阵列首次产出 | `Event::ParticleMade` |
| `first_dense_core` | 制作 | 任意一颗致密核 | `Event::DenseCoreMade` |
| `family_set` | 观察 | 图鉴里任一族全部点亮 | `Event::FamilyLit` |
| `primal_order` | 交付 | 终局最后一项：完成原初合金订单 | `Event::PrimalOrderDelivered` |

## 待设计

- 任务奖励：设计只说“奖励不替代任何必需首件”，奖励内容与数量未给，数据不写奖励。
- 完成通知的文案、任务书界面、与里程碑勋章不重复提示的具体规则：未给。
- “保持 10 分钟”按核心连续点着计：熄火即清零重新计时；若应为累计 10 分钟，需维护者确认。
- “取走产物”“看到残液还原”等由设备层判定并报告事件，具体触发点（谁调用）未给。
- “抵达”型任务只要求到访并取芯，是否需要记录具体区域：未给，事件不带区域。
- 任务章依赖的任务书系统由工具类提供，不在本组。

## 接线时需要的东西

- 数据条目 kind 为 `data`，不需要物品或方块登记；任务书读取 `order` 排版。
- 各设备在对应时刻调用 `Book::on_event`；每个模拟帧后调用 `observe_core(core, dt_ms)` 与 `observe_tower(tower)`。
- 返回值是本次新完成的任务，用于弹一次通知；`Book::save/load` 随玩家进度存档。
- 致密核“整族点亮”的判定见 `endgame_cls_dense_core::Collection::family_complete`（#634），完成时报告 `Event::FamilyLit`。
