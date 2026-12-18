# 设计原则：经典方块沙盒的短板与我们的做法

**状态**　已采纳，作为长期原则。每次新增机制先对照本文：它是否重新引入了下面某个短板。「落点」一栏写出对应实现或设计文档，标“计划”的尚未实现。

## 技术与性能

| 短板 | 原则 | 落点 |
| --- | --- | --- |
| 逻辑单线程，大型工厂越建越卡 | 模拟层是不依赖引擎的纯 Rust；按事件时刻推进，空闲机器不占计算；区块加载、网格和光照放工作线程 | `crates/mw-core`、`crates/mw-machine`、`crates/mw-world`；[决策 0001](../decisions/0001-simulation.md)、[0002](../decisions/0002-runtime.md) |
| 区块卸载后机器就停，基地必须一直开着 | 模拟与渲染分开；远处基地离线时按速率整段结算，不逐刻模拟 | 计划：`crates/mw-machine` 的离线结算；[M1 工厂规则](simulation/factory-orders.md) |
| 方块 ID 与材质数量上限低 | 方块编号 32 位，状态族与调色板独立编码，材质分页按需加载 | `crates/mw-world`、`assets/packs/default`；[资源包格式](art/resource-pack-format.md) |
| 远处看不清，视距代价高 | 远景细节层级与合并网格，视距靠网格合并而非加载更多区块 | `client/graphics`、`client/stream` |
| 光照只有明暗 | 光照带颜色，灯具可着色 | `crates/mw-world` 光照模块 |
| 存档与内容格式随版本破碎 | 内容数据驱动，存档带版本与整数计量，旧存档可迁移 | `crates/mw-save`、`crates/mw-content` |

## 玩法与节奏

| 短板 | 原则 | 落点 |
| --- | --- | --- |
| 背包小、整理繁琐 | 容量靠升级与收纳容器扩展，自动整理与快速存放；中期有联网存储 | [backpacks](tools/backpacks.md)、[inventory-sorting](tools/inventory-sorting.md)、[storage-network](logistics/storage-network.md) |
| 合成要背配方 | 游戏内配方查询与过程图；量产用工艺卡自动合成 | [recipe-lookup](tools/recipe-lookup.md)、[autocrafting](logistics/autocrafting.md) |
| 物流靠漏斗与红石，又慢又绕 | 物品管、流体管、传送带分档，货物带目的地，可读的停工原因 | [early-pipes](logistics/early-pipes.md)、[pipes-by-material](logistics/pipes-by-material.md)、[routed-pipes](logistics/routed-pipes.md)、`crates/mw-logistics` |
| 随机掉落与刷怪拖慢进度 | 确定的良率代替随机报废；前期不靠刷怪；环境危险不直接致死 | [决策 0004](../decisions/0004-progression.md)、[industry-core 电路与良率](industry-core/circuits.md) |
| 成长曲线中段空洞，终局缺内容 | 一条连续成长线，从手工到终局巨构，每档有可见的新玩法 | [0004](../decisions/0004-progression.md)、[endgame](endgame/README.md) |
| 等待原因不透明 | 任何停住的设备都能读出原因与缺口数量 | [物流通则 6](logistics/README.md) |
| 惩罚过重，一次失误丢失长期成果 | 不暗中销毁货物；拆除与失败都可回收；失败只送回安全点 | [物流通则 3、5](logistics/README.md)、[world 防护](world/README.md) |

## 内容与生态

| 短板 | 原则 | 落点 |
| --- | --- | --- |
| 改内容靠反编译和补丁，扩展之间互相冲突 | 内容数据驱动，加资源包叠加；模块边界清晰、依赖方向由检查脚本强制；以后开放正式扩展接口 | `tools/check_structure.py`、`crates/mw-content`；[ARCHITECTURE.md](../../ARCHITECTURE.md) |
| 内容 id 冲突、名称不统一 | 每个内容一个全局唯一的 `base:xxx` id；各类清单登记，跨类只引用 | [confirmed-decisions](confirmed-decisions.md)、各类 `content*.md` |
| 体量失控，条目多到无法评审 | 装饰与变体用数据驱动展开；首版只做机制性条目 | [confirmed-decisions](confirmed-decisions.md) |

## 使用方法

- 新设计篇的“接入成长路线”一节，需要对照本表，说明是否触及某条原则。
- 与某条原则冲突的取舍，要在“待维护者确认”里明确写出冲突点。
- 表中标“计划”的落点，在实现完成后改为具体链接。
