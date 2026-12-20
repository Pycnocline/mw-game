# logistics-routed-pipes 分片

物流“调度节点与模块”6 项：调度节点、收货模块、供货模块、维持模块、请求台模块、调度芯片。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类（machine、component） |
| `fields.mount`、`faces`、`module_slots` | 调度节点装在管段上，面向一个容器，最多插 2 个模块 |
| `fields.accepts`、`has_priority` | 收货模块接受指定或任意物品，带优先级 |
| `fields.offers`、`whitelist`、`reserve` | 供货模块把容器内物品提供给请求，可设白名单和保留量 |
| `fields.keeps`、`subtract_in_flight` | 维持模块让容器保持目标数量，扣除在途量后才补请求 |
| `fields.order`、`target` | 请求台模块由玩家选物品和数量，向网络下单 |
| `fields.part`、`used_by`、`holds` | 调度芯片是节点与各模块的存储与路由芯片 |

规则见 `mw_pathfind::logistics_routed_pipes`；选源与选宿沿用 `mw_pathfind::supply`。

## 待设计

- 配方：说明列没有给出任何配方、耗时或所需机器，本分片不含 `fields.recipes`。
- 优先级的取值范围与默认值、供货白名单的项数上限、保留量的上限：没有给出。
- 请求台的订单上限、订单取消与超时规则：没有给出。
- 同一节点里同类模块能否插两个：说明列只写“最多 2 个模块”，代码按不限类型处理，收货取最高优先级、供货取最小保留量，待确认。
- 调度节点的传输速率与耐温：没有给出。
