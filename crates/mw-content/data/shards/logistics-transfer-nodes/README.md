# logistics-transfer-nodes 分片

物流“筛管、限量管、抽送节点”6 项：筛管、限量管、抽送节点、提速件、物流探针、滤网片。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类（line、machine、upgrade、tool、component） |
| `fields.whitelist_max`、`passes` | 筛管白名单最多 9 项，只放行名单内物品 |
| `fields.scope`、`cap` | 限量管管的是其后容器，按物品种类分别限量；上限由玩家设定，没有固定数值 |
| `fields.interval_ms`、`packets_per_pull` | 抽送节点每 1,000 毫秒抽一包 |
| `fields.destinations` | 目的地为有序列表，按顺序找第一个有空位的 |
| `fields.step_ms`、`max_per_node` | 提速件每个缩短 250 毫秒，最多 3 个，即最短 250 毫秒 |
| `fields.shows`、`reads` | 物流探针查看目的地列表、限速和等待原因 |
| `fields.sieve_part`、`used_by`、`part` | 滤网片与抽取头的用途关系 |

规则见 `mw_logistics::logistics_transfer_nodes`。

## 待设计

- 配方：说明列没有给出任何配方、耗时或所需机器，本分片不含 `fields.recipes`。
- 抽送节点“一包”的件数：说明列未写，代码沿用物品管的包大小 4 件（`belt::PACKET`），待确认。
- 限量管的上限范围与设定界面：没有给出。
- 筛管与限量管的通过速度、耐温档：没有给出。
- 物流探针的显示格式：没有给出。
