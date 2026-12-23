# 玩法装配与回放

本页对应 #792。桌面玩家仍从方块、工具和背包操作。无窗口宿主让开发者重放同样的规则，在没有显示设备的环境中查验一台设备、一条生产线或整局存档。新增玩法通过命令和快照开放，窗口、图标和渲染由客户端另行接入。

## 重放一条生产线

在仓库根目录运行。发电机和加工机之间只隔一格电缆。投入一份燃料和六件原料，安排三批冲压。运行结束后应得到 3 件成品，耗能 60,000 毫单位。去掉布线行重跑，原料仍为 6，产出和耗能均为 0。

```sh
cat > /tmp/line.log <<'LOG'
0 1 1 0 base:block_power place 3 0 0 base:generator
0 1 2 1 base:block_power fuel 3 0 0 base:coal 1
0 1 3 2 base:block_power place 3 0 1 base:cable
0 1 4 0 base:machine place_machine 3 0 2 1 1 64
0 1 5 1 base:machine insert 3 0 2 1 6
0 1 6 2 base:machine order 3 0 2 1 3
LOG
cargo run --locked -p mw-headless -- --modules all --log /tmp/line.log --steps 200
```

每行依次写绝对步号、玩家号、操作号、系统预期修订、目标和命令。一步为 50 游戏毫秒。操作号在同一玩家的所有系统间共用，重试须保留原编号和内容。日志是受信任的本地输入，身份 0 保留给宿主。联机不能把自报身份或整行日志直接转发给底座。

默认仅启用固定负载电网，原有电力日志可省略目标。`--modules all` 装配全部玩法，`--shards crates/mw-content/data/catalog` 另加载内容目录。登记册包含稳定名称，具体行为由启用的模块决定。分片标识经底座冻结，同类内建条目与分片只登记一次，重复分片和跨类冲突会报错。

可在新目录用 `--save DIR` 保存，下次加 `--load DIR`，沿用相同的模块与分片参数。日志从存档所处的绝对步号继续。可重复指定 `--disable base:farm` 等选项，关闭的模块不参与调度，读入的未知域随存档保留。默认电网及全套模式使用各自的装配清单。

## 状态和边界

| 操作 | 模块及其负责的状态 |
| --- | --- |
| 放机器、供电、拆线 | `power` 提供固定负载电网和独立的方块电网。桌面工场把方块电力、加工和管线接到同一个工厂。`--modules all` 下由 `block_power` 和 `machine` 联合结算。电缆断开或电力模块停用时，固定负载电网不会补供。 |
| 加工、装卸、取货 | `machine`、`structure` 处理机器、熔炉、冷却架与结构。容器与在途归 `logistics`，介质和访问权限归 `vault`，井与田归 `fluidfield`，落地物归 `drops`。订单与交期回归仍由原模拟器负责。 |
| 扩大发电与生产 | `thermal`、`gridstore`、`reactor` 分别负责热力与可再生发电、储能和输电、反应设备。宿主提供输入和负载，独立测量的电量不能重复分配。 |
| 经营与成长 | `farm`、`diet`、`husbandry`、`culture` 处理种植、饮食、饲养与培养。`research` 使用规则库默认图，`gear` 管装备，`economy` 接收宿主核实的任务贡献。 |
| 探索、建家和共享 | `survey` 按种子、已保存区块和流体田实存查询，个人路标由地图保存。`claims` 管队伍、领地和个人家，旧家仅可导入一次，世界出生点由宿主管理。`worldext` 优先读取旧区块，仅对缺块采用存档锁定的生成器版本。`gates` 处理通行与门。 |
| 守卫、仪式和扩建 | `combat` 处理敌对生物与炮塔，`magic` 记成分与仪式，`endgame` 管巨构，`automation` 负责库存提醒与寻路。提醒不会凭空创建制作订单。 |
| 远行、年表和联机 | `settle` 处理追帧。`chronicle` 按基地授权查询与投递，宿主负责确认消息。只读场景同步在[独立网络工作区](../../network/README.md)，服务启动时用 `--world` 和 `--access` 指定存档与授权表。 |

桌面接线复用原有存档格式和工场，不在后台再推进一套无窗口世界。地形、玩家背包和视图仍由桌面宿主持有，方块交互的即时结果交回宿主。跨模块交换由宿主校验、一次提交，模块不直接依赖其他接线模块。普通玩家没有修改世界时钟、伪造任务贡献或向外部服务发送请求的入口。

窑体部件的拆除语义：拆掉普通窑炉或冷却架时，当前设计只移除该设备行并掉落部件方块本身；炉内炉砖、无物料口模式下的在制批次和冷却架上的物品计数不退回（仅带物料口的冶炼炉经 `take_dropped` 退回已入炉的矿石、热锭、炉渣与烟尘）。`FurnaceBricks` 与 `RackPut` 命令（例如 `furnace_bricks 1`）是受信宿主入口，只增加数量而不扣背包物品；未来接入客户端窑体窗口时由宿主在提交命令前扣除物品。读档后在首次 `apply`/`apply_formed` 时对照已载入地形校验，清除对应方块已消失的残留行；未载入区块保留到区块载入后再校验。

## 接线与追帧入口

- 在日志中用 `0 1 1 0 base:survey scan 1 0 0 0` 检查出生区附近的实际资源。另存时保留原区块、名称表、生成版本和停用域。首次导入本机家的目标玩家为 1。旧家不会覆盖已设的家，也不移动世界出生点。
- 调度台先执行 `place 0 0 0 1 7` 和 `watch 0 0 0 base:coal 5`，再执行 `bind 0 0 0 base:coal 3 0 0 0 2 0 0 4`。每条命令的目标均为 `base:automation`。此例把一个监听名绑定到物流编号 3，检查箱子 (0,0,0) 到 (2,0,0) 能否运送 4 件。每秒读取目标箱实存，按有向线路、过滤条件、入线空位和收货余量寻路。手工站点仍可独立回放。绑定后禁止手改读数。
- `--modules line` 只装配固定负载电网、机器与追帧。用 `--offline-to 25500 --offline-budget 1` 指定目标游戏毫秒和结算步数上限。检查输出中的 `reached_ms`、`done` 和 `dormant`。尚未追平时可用 `--save DIR` 保存，再以 `--load DIR --steps 0` 继续同一目标。固定供电、单机单槽且未来整周期有证明时才跳算。指令、停电、物料或预留边界和联合结算走事件路径。无法证明交期时显示 `None`。
- 目录投递使用 `--bridge-dir DIR`。只在文件持久化后确认。与 `--save DIR` 配合可在失败后续投。网页控制台的启动、访问与权限见[控制台说明](../../web/README.md)。它绑定本机回环，读取本次运行终态。库存来自已授权发布的库存读数。

## 验证和测量

[29 项逐条验收](../reports/acceptance-792.md)列出每个问题对应的断言和测试入口。

```sh
cargo test --locked -p mw-headless
cargo test --locked --manifest-path client/Cargo.toml -p mw-play --test wiring_replay
cargo run --release --locked -p mw-headless -- --bench module/
cargo run --release --locked -p mw-headless -- --bench industry
cargo run --release --locked -p mw-headless -- --bench scale
cargo run --release --locked -p mw-headless --example shared_grid
bash network/check.sh
```

- [命令样例](../../apps/mw-headless/src/wiring/catalog.rs)及[扩展样例](../../apps/mw-headless/src/wiring/more.rs)同时用于装配、回归和基准。逐项对照一次推进、切段读档、重复命令和 1、2、4、8 线程。全局用例逐条核对真实分片，再重放全部命令。停用用例每次去掉一个模块，核对其余系统仍可运行和存读档。
- [桌面回放](../../client/play/tests/wiring_replay.rs)固定同一组操作，检查抽取量、盘中和箱罐库存、管内与收货端数量、散货。在旧版只复制 `repeat_sandbox_operations` 及其导入，去掉文件末尾的 `mod desktop_runtime;`。新增的宿主回归依赖迁移后的入口。
- `--bench module/` 可用更长的名称筛选。每个样例预热两次，测量十五次，从内存读档开始，包含命令、推进和摘要，排除建池。适合发现回归，少量样本的高分位不能代表长时间运行。
- `--bench scale` 固定种子、负载与拆接时间，在单网和多网下同时推进发电、重布线与区块生成。每 250 游戏毫秒核对逐台电量和区块，按每档单线程耗时计算倍数。标准输出是摘要，标准错误是计时、积压与进程内存峰值。地形和布线可以重叠，耗时不能相加。此场景衡量并发探索负载，不能推算纯工业吞吐或桌面帧率。

- `--bench industry` 测量 32 条相互独立的真实产线。每个工作线程在本地建局，统一起跑。只统计结算，按最慢工作线程的累计时间计算倍率。每线 50 批，核对 100 件投入、50 件产出、100 万毫单位耗能和 20 万毫单位余量。不能用于推断单网、多玩家或渲染帧率。

- `--example shared_grid` 在一张星形电网上放十万台单槽机器，分别以满供、限供测首次开工与已开工的结算。1、2、4、8 线程运行同一算法，每次都核对逐事件对照和手算值。机器页和配电共用宿主预算。详见[实测数据与适用条件](../reports/shared-grid-935.md)。
