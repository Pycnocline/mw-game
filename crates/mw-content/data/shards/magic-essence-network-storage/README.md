# magic-essence-network-storage 分片

谐质管道、三级存储元件、转换口、供给口、终端与过滤器，共 8 项。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class` | 登记册类：`machine`、`component` |
| `fields.tiers` | 管道可用档位范围 |
| `fields.reuses_rule`、`per_segment_limit`、`dyed` | 管道复用的限速规则、逐段限速、单独染色标识谐质 |
| `fields.kinds`、`capacity`、`accepts` | 元件最多容纳的种类数、总容量（谐）、收哪些种类 |
| `fields.between` | 转换口连接的两端 |
| `fields.claims`、`per_s` | 供给口领取的清单与每秒上限（谐） |
| `fields.functions` | 终端的功能 |
| `fields.mounted_on`、`passes` | 过滤器装在哪里；放行规则 |

规则见 `mw_magic::magic_essence_network_storage`。

## 暂定

二、三级元件与过滤器的说明列标“提议”，标 `provisional: true`。

## 待设计

- 管道的逐段限速数值：说明列只写“复用 `base:fluid_pipe_t*` 的规则”，规则不在本包实现（本包不依赖流体包），数据只记录复用关系。
- 1 级元件“4 种”是哪四种：说明列没限定，规则按任意 4 种处理。
- 转换口的速率、供给口之外的各口限速：没给，没有编造。
- 终端下单的批次编号、设备批次清单的来源：由调用方给出；本规则只做整单预留。
- 供给口一次只服务一个批次；多批次排队与优先级没给。
- 各设备、元件的合成配方：没给，没有 `recipes`。
- 游离谐在谐谱里的位置：本包的 `Essence` 只有十种，网络里用 `Kind::Free` 表示第十一种。
