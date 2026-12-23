# mw-game 运行架构

[愿景](VISION.md) · [开发路线](ROADMAP.md) · [模拟决策](docs/decisions/0001-simulation.md) · [部署决策](docs/decisions/0002-runtime.md)

**产品定位**　mw-game 是方块沙盒底座，工业工厂是建在其上的大型玩法包，先底座后工厂，见[决策 0007](docs/decisions/0007-platform-and-dlc.md)。下文“底座”一词在三层分层里特指运行内核 `mw-runtime`，是整个底座的一部分。

**当前能力**　M0 回放器、M1 工厂和[桌面试玩](client/README.md)已可独立运行。网络原型能验证加密连接，尚未交付联机版本。

## 同一份规则，三种运行方式

| 入口 | 如何执行 | 谁写世界和库存 |
| --- | --- | --- |
| 单人 | 游戏进程内按需启动本地模拟，命令和快照通过内存队列传递 | 本地模拟实例 |
| 远程联机 | 游戏进程运行输入、预测和渲染，通过网络连接指定服务器，不启动第二个世界 | 远端服务实例 |
| 独立开服 | 单独的无界面可执行程序加载配置、存档、模拟和网络，无需启动游戏客户端 | 独立服务实例 |

一个世界在同一时刻只允许一个写入者。切换本地与远程世界前，先停止向旧实例提交命令，完成保存或断开连接，清空预测与旧快照。联网中断不能在客户端偷偷创建可写的本地副本。

## 模块如何依赖

新接入的模块与宿主边界见[玩法装配与回放](docs/guides/wiring.md)。物品表、方块与矿种的登记顺序见[数据装配指南](docs/guides/content-registration.md)。

### 三层分层约定（见[决策 0006](docs/decisions/0006-foundation.md)）

- **规则库**（现有的纯无图形规则包，如 `mw-power`、`mw-crops`）：纯 Rust、无 I/O、无线程、不依赖底座或接线模块，只暴露类型、函数与 trait。
- **接线模块**（`mw-mod-<线>`）：依赖底座 `mw-runtime` 与所需规则库，把规则库登记为底座中的系统、标识、事件、命令、存档域与只读快照；接线模块之间禁止互引，只经事件、命令与公开查询协作。
- **编排层**（玩家操作编排为 `mw-actions`；装配与宿主编排另有 `mw-packs`、`mw-factory-host`、`mw-vault-host`、`mw-rehearsal`，见 `tools/foundation_rules.py` 的 `ORCHESTRATION`）：位于接线模块之上，按操作表把一次玩家操作拆给多个域，合并核对守恒、读写集与修订后再应用；只做聚合编排、不含玩法规则，允许依赖接线模块（域包）与底座，接线模块与规则库不得直接或间接反向依赖它，接线模块之间仍只经事件、命令与公开查询协作。
- **底座**（`mw-runtime`）：提供确定性并行调度、分类注册表、双缓冲事件、幂等命令、存档与版本迁移、快照与共享线程池预算；不认识任何具体玩法，不依赖图形、窗口或异步运行时。

### 现有模块清单

- `mw-core` 保存共享定义。规则只读游戏时钟和显式输入。
- `mw-play`、`mw-ui` 和 `mw-chat` 直接依赖 `mw-core`，通过 `client-i18n` 特性共用 `mw_core::i18n` 的语言表。桌面宿主读取资源包并一次安装覆盖层，切换语言后物品显示名、游玩提示、界面与聊天同步更新。存档保留稳定标识。独立服务端和回放器不启用该特性，无需加载客户端词条。
- `mw-settle` 按事件时刻推进离线基地，限制每次结算预算并汇总事件，机器与库存实现由宿主传入。
- `mw-genome` 提供整数判定、遗传、突变、气候窗口、产出余数与品系存档。环境与容量由调用者提供，不访问世界。
- `mw-power` 是独立的电网模拟：拓扑、分配、结算三层，只收发整数数据，不读世界。分配算法通过 `Allocator` 替换。 设备组件规则（`power_materials`：机壳定能级、控制板定工位、驱动件定超频）为纯整数函数；测试读内容分片，因此仅测试引用 `mw-content`。
- `mw-bridge` 处理聊天桥接的文本格式、重试间隔和流量限制，不连接聊天服务。
- `mw-power-opt` 提供可替换的电网分配策略，只从电网快照计算供电方案，不读写世界。
- `mw-magic` 是谐质成长线的内核：谐谱与按配方推导、析谐炉（输出保护）、谐锅、区域谐场与谐场塔、注谐稳定度与进度、谐能发电与防套利检查。只依赖 `mw-power`（仅测试引用 `mw-content` 读分片；析谐炉与发电走 `PowerClient` 与电网对接），物品用字符串键，不读世界、物品表和存档。内容数据与方块接线在后续批次。
- `mw-reactor` 按整数资源量计算反应堆、堆室和聚变环三个模块的运行与停机。端口资源由调用方给出，不读取世界或电网。内容组规则（`power_*` 模块）测试读内容分片，因此仅测试引用 `mw-content`。
- `mw-structure` 只识别多方块结构：蓝图、四向旋转、伸缩段、端口、缺口报告，事件触发重新检查，不读机器和电网。成形后的结构做什么由上一层读它的事件决定。 工业结构规则（`industry_structures_1`：炉膛工位、动态炉温、冷却器、端口解析）为纯整数函数，测试读内容分片，因此仅测试引用 `mw-content`。
- `mw-enclosure` 只做自由围合空间的成形检测（巨型厂房用，见 #1531）：按列保存内部游程，返回缺口坐标与边界摘要，检测按格数预算分步推进，改动只重检碰到的那一间。哪些方块算墙和门由调用方分类，不认识厂房条件、机器与内容分片。
- `mw-plant-hall` 是厂房条件与洁净度模型（见 #1531）：在 `mw-enclosure` 给出的内部上汇总能力点、按类型条件表列缺项、按游戏时间整数推进洁净度、判定嵌套层数。条件表由内容层声明，不认识设备与配方。
- `mw-plant-line` 是整厂聚合运算（见 #1531）：同型号同配方设备合成工位组按 50 毫秒游戏刻推进，在制批次按进度合批记数，物料账分在途、库存、预留、待发与已交付，吞吐与缓冲按件计、流体每 100 毫升折一件。只用 `mw-machine` 的配方类型，不读世界与厂房条件；逐台参考实现只在测试里。
- `mw-sea-lane` 是港口航线（见 #2130）：两座码头结成航线，一艘货船来回跑，岸桥一箱一箱装卸，货只在发货堆场、船上、到货堆场三处之一；按 50 毫秒游戏刻推进，航程由两头的距离决定。没有依赖，只认坐标和货物编号，不认识方块、电力和画面。
- `mw-plant-parts` 是组件拼成的设备怎么分组：收下各件占的长方体和用途，按有一面相贴连成组，给出哪些工位配得上控制柜、配电柜和上下料台、缺哪种。只用 `mw-world` 的坐标，不认识方块名称、配方、电力和存档；`mw-mod-plant` 和 `mw-mod-machine`（不进厂房的大机器）用它。
- `mw-zone` 是网络的分区排队与借用（见 `docs/design/foundation/breathing-network.md`）：按 50 毫秒游戏刻做排队请求，本区先做、余力借相邻分区一跳，整数确定、可存读。无任何依赖，不认识世界、物品和电；分区划分、花费和缓存由库网一侧决定。尚未接入游戏。
- `mw-ring` 是巨构大环的环面坐标：把环的表皮摊平成 480×80、两个方向首尾相接的方格地，与世界坐标互换，并给出朝上方向、长度拉伸、哪些格能盖和重力范围。无任何依赖，不认识方块、玩家、存档和图形。甲板能盖能挖，圆弧边缘只能走。尚未接入游戏。
- `mw-motion` 是会动的空间的姿态：给定游戏时间，直接算出一套方块格子的位置、朝向、线速度和角速度，支持平滑变速、停到整数分度、一个空间挂在另一个空间上。姿态不逐帧累加，存档和联机只需几个数。无任何依赖，不认识方块、玩家、存档和图形。尚未接入游戏。
- `mw-physics` 是底座统一物理规则库（见[决策 0011](docs/decisions/0011-unified-physics.md)）：定义材质、参考系样本、受力请求、接触结果与错误类型，提供多星球重力场、有理 `120 Hz` 固定步时钟、随体参考系惯性项与静止快路径、`Drive`/`Pose` 及弯曲环面物理半径/基底适配器，并预留 `contact` 模块供接触与摩擦求解器接入。只依赖 `mw-motion`、`mw-ring` 与 `mw-space`，不依赖 `mw-runtime`、`mw-world`、玩法包、网络或图形库。
- `mw-space` 是附着空间的规则：主世界之外自带静止格子的空间（大环、载具），格子可直可弯。给出格子、空间内、外层三层坐标互换，上下空间时位置、速度和视角的换算，以及此刻该跟着哪个空间。只收一个姿态，不问来源；依赖 `mw-motion` 与 `mw-ring`，不认识方块、玩家输入、存档和图形。尚未接入游戏。
- `mw-space-store` 保管附着空间里的方块：按格读写并给出变化清单、首尾相接的格子、与世界成批互搬、一个空间拆成两个，按 64 格分页存档，每个空间带一段附加数据。搬运全有或全无，箱子和机器内容由持有者照搬运清单改位置。只依赖 `mw-world` 与 `mw-save`，不认识姿态、玩家和图形。尚未接入游戏。
- `mw-vehicle` 是方块拼成的载具的物理（见 `docs/design/world/vehicles.md`）：一堆方块当成一个有重量、重心、浮力和升力的整体来推进，会撞碎、断开和进水，位置写成 `mw-motion` 的姿态。地形由调用方只读提供，不认识方块表、玩家、存档和图形。求解器用第三方 `rapier3d`，不出现在公开接口里。经 `mw-fleet` 接入单机。
- `mw-vehicle-plan` 是现成载具的图纸：每种车由哪些方块拼成、要多少部件、对应哪件“整车”物品，只有数据，不依赖别的包。
- `mw-fleet` 是车队：从载具核心出发找出相连的方块，搬进 `mw-space-store` 的附着空间并交给 `mw-vehicle` 推进；撞碎和断开时两边一起改，停稳后摆正放回世界；周围没加载就冻结，姿态和进水写进空间的附加数据。规定每种方块多重、多耐撞、是什么部件。空间表由宿主持有；不认识玩家、画面和存档文件。单机由 `mw-play::spaces` 接入：右键驾驶座出发和驾驶，车身按空间建网格，车轮和桨另画。联机时 `mw-network` 的服务端跑同一套推进，方块变化记进交接日志；客户端用 `Playback` 照服务端给的姿态摆放，不算物理。
- `mw-space-walk` 把玩家接到附着空间上：把空间里的方块变成 `mw-player` 看到的视图（含环的骨架和不可盖的边缘），每帧决定跟着哪个空间，换空间时接上位置、速度、视角和插值，并把人从扫过来的方块里推开。只改传入的 `Player`，不写方块、不推进姿态，被夹住只报告。客户端与服务端共用。单机由 `mw-play::spaces` 接入：走路用格子坐标，一帧的其余部分看到换回主世界的坐标；画面见 `mw-space-mesh` 与 `mw-graphics`。
- `mw-forge-ring` 是熔星炉外环的规则：环心和朝向怎么由控制器算出、多快转一圈、铺哪些方块。角度只由游戏时间决定，所以单机和服务端各自建出的环一样。只往传入的空间里放方块，不管什么时候建、什么时候拆。
- `mw-rack` 是通用机柜的换算规则（见 `docs/design/foundation/rack.md`）：定制机和服务器软件的目录、机柜插槽、汇总成算力等几个数字。无任何依赖，不认识世界、物品和电。经 `mw-rack-site` 接入单机。
- `mw-rack-site` 是机柜在世界里的落点：方块位置、每格插槽内容、叠放分组、插拔与拆除返还、存档字节，以及部件和物品名的对应。只依赖 `mw-rack` 与 `mw-world`。单机经 `mw-vault-host` 接入：它跟随世界事件、退还部件、存 `rack-cabinets` 域，并把贴着控制核的机柜算力交给库网分区。
- `mw-oredist` 加载区域矿表并计算矿团、流体田分布，复用地形与流体田类型，不创建世界或加载区块。轨道位的虚拟坐标与矿床区间查询也由它给出。
- `mw-machine` 是加工机器（实现 `mw-payload` 的 `BlockEntityPayload`，域名 `machine`，只带输入、输出库存与未完成批次的投入，物品按键名）：配方、批次、进度、输出预留，以及按整数毫秒驱动机器与电网的 `Plant`。登记层提供工厂物品与方块入口，按旧版顺序穿插 `mw-sandbox` 的建材和家具。单机模拟只通过 `MachineView` 与 `ItemIo` 对外；`MachineFace` 是机器与物流线之间唯一的适配器，`Factory` 把传送带和流体管作为电网客户端与机器同钟运行。 `MachinesSave` 和 `PowerSave` 实现 `mw-save` 的 `Persist`：机器库存、订单、进行中的批次（物品按名称，经 `ItemNames`），以及发电机燃料和储能电量，都按方块位置存；读档时先停放，机器方块出现的那一刻取走，所以不必等区块加载完。
- `mw-thermal` 结算热力转换及可再生发电，外界提供环境条件、可用燃料和存储空间，发电量交给调用方接入电网。内容组模块（如 `power_fuel_generators`）只做登记 id 到现有预设的查表，测试读内容分片，因此仅测试引用 `mw-content`。
- `mw-industry` 管理生产、资源和运输状态。产线只接收当前时刻的一组指令，交期计算只读取当前生产状态。只有模拟实例可提交事务。
- `mw-crops` 按游戏时间计算作物生长、杂交、野生植物和温室阵列，复用遗传判定与累计器，外界提供环境与库存。
- `mw-pathfind` 独立计算物流路由与优化，只在测试中与既有物流寻路对照。实际运输、装卸和货物归属由物流层管理。
- `mw-steward` 根据库存与注入的配方信息判断自动化规则，输出建议操作，由宿主执行。
- `mw-simulator` 持有预排指令，按时间和序号调度。未来指令和期望值留在回放器中。测试时把尚未发生的指令删掉，核对两次运行在同一时刻的交期一致。
- `mw-player-store` 提供联机玩家检查点接口 `PlayerStore`。本地实现 `LocalPlayers` 按 `mw-session` 的稳定玩家号分片，以 `mw-items` 的物品表解析两套背包，借 `mw-save` 的同一世界批次发布分片索引。只保存权威快照，操作、权限和跨分片物品交接仍由上层负责。`encode_inv/decode_inv` 公开单套背包的线上编码（物品用稳定键），服务端背包同步查询（`MWK1`）用它搬运，客户端 `mw-play` 只借它解码，不读分片。见[联机玩家检查点](docs/design/foundation/online-loop.md#联机玩家检查点)。
- `mw-player-db` 是玩家分片的本地数据库后端（每世界一个 `players.db`，SQLite WAL）。只实现 `mw_save::generation::SaveIo`，经 `mw_player_store::BlobPlayers` 使用；编码与索引不另写一份。世界用 `player-backend` 域声明绑定，文件后端见到它就拒开。运行内核、规则库和客户端不依赖它。独服默认仍是文件分片，停服执行 `mw-network player-db 世界目录` 后该世界改用数据库。客户端连接库关掉 `mw-network` 的 `player-db` 特性，不带数据库驱动。
- `mw-journal` 是联机权威的交接重做日志：按序追加、`crc32` 校验、分段（8 MiB）、只容忍末尾截断记录，载荷对它不透明（域名、修订、暂存字节、回执字节）。只依赖 `std`，不读世界也不认识玩法；首版只写不删，回收接口 `prunable/prune` 仅供测试。设计见[领域契约与 `mw-actions`](docs/design/foundation/actions-contract.md#4-1140命令校验玩家分片与交接日志)。
- `mw-accounts` 是内部测试用的账号密码认证，账号只存在开服机器上。宿主只经 `Accounts` 接口使用它，换统一认证平台时另写实现，联机协议与权限不改。密码只存加盐慢哈希，客户端只保存登录凭证。
- `mw-relay` 是联机中继的数据报格式和状态机：开服机器没有公网 IP 时主动连出到中继，玩家连中继的房间端口。中继原样转发，不解密。本包不开套接字、不开线程、不读时钟，只依赖 `aws-lc-rs`（随机数与 HMAC）。套接字和线程在 `apps/mw-relayd`。用法见 [mw-relay](crates/mw-relay/README.md)。
- `mw-session` 用显式输入推进联机会话状态机。线格式由 `mw-wire` 处理，传输由 `network/` 负责，生产结算由 `mw-machine::orders` 负责，三者都不直接接入本包。
- `mw-coord` 是世界格子坐标的统一类型：`Coord` 默认 32 位，打开特性 `wide` 后是 64 位，水平可到 1000 亿格；附平移、求差、散列和读写字节的小工具，以及水平边界 `HORIZONTAL_LIMIT`。零依赖。已换好的包列在 `tools/ci/basic.py` 的 `WIDE`，两种宽度都要能编译（PR 基本检查会查），其余包换完后再翻转默认值。写法约定见该包的模块文档。
- `mw-world` 保存体素世界：方块注册、区块存储、加载规划、变更事件、天光与方块光传播、流体模拟、方块状态与形状、逐面、合并面与远景粗网格（`LodMesher`，接缝用 `CoarseView`）的顶点数据、方块光色调（`TintField`）与多盒子模型方块（`Shape::Parts`，线缆、管道、机器）。只依赖 `mw-coord`，不依赖其他模块与图形库，供生成、客户端、服务端共用。区块数据按行去重常驻：光照一律存成 `LightRows`，方块在放入世界和取走改动时收拢（`Chunk::condense`），写入时自动展开，读法与逐格结果不变，也不影响存档格式；`World::memory` 给出字节读数。流式加载用 `World::settle_plain_light` 当场写好填满的和开阔天空的区块光照，其余才整区泛洪；`estimate_sky` 给还没算完的区块估直射天光，只供网格先上屏，不写回世界。
- `mw-chronicle` 用整数坐标和方块编号记录基地变化，提供历史查询，不依赖世界实现。
- `mw-wire` 编解码区块与实体增量，校验帧与标识映射。只引用世界数据，不负责会话控制或网络收发。
- `mw-save` 保存世界：只存玩家改过的区块（8×8×8 区块一个区域文件，游程编码，整体换名写入，带校验）和元数据（种子、出生点、方块名称表、调用方自定记录）。方块写名称表，读档按名称换成当前编号，名称表只增不改。存储在 `ChunkStore` trait 之后，`SavedSource` 把存档接到 `ChunkSource`：存过的读档，其余交给生成器。只依赖 `mw-world` 与 `mw-coord`，不认识具体生成器；出生点和保底点由调用方编码成文本记录。损坏的区域文件改名留存，不覆盖。方块以外的状态（机器库存、燃料、物流标签表等）经 `StateStore` 按域名整体存取（带校验、换名写入，坏文件改名留存），持有者实现 `Persist` 说出域名、编码和还原自己的状态，`Writer`/`Reader`/`encode_entries` 提供小端编码和“每个方块位置一段”的排列；本包不认识这些内容。
- `mw-console-auth` 管理一次性配对码、设备令牌摘要及撤销记录。随机值和时间由外部传入，不建立网络连接。
- `mw-migrate` 在存档边界按版本迁移数据，使用存档层提供的读写接口，具体版本的转换与文件提交分开处理。
- `mw-worldgen` 从种子按区块生成地形、群系、洞穴（隧道、深处空腔、很深的裂谷）、洞穴植物、矿床、稀有矿团（别的包登记的矿块，经 `Palette::with_rare_ores` 交给生成器）、树木、地表花草、深层岩与随地貌带变化的岩层（石灰岩、砂岩、冻土、淤泥、苔石），并搜索出生点。只用整数运算，只依赖 `mw-world`，经 `ChunkSource` 接入。高度、气候、矿床来源和各生成阶段都在 trait 之后，可单独替换。
- `mw-ruins` 根据种子与环境计算遗迹、浮礁布局，生成规则独立于客户端及实际区块写入。遗迹档案柜位置、遗迹锚点查询和试验地块的格布局也在此（见 `docs/design/world/late-placement.md`）。`home` 子模块给出底座版遗迹阶段与宝箱内容，客户端 `mw-play` 在默认预设上接入（`client/play/src/openable/ruins.rs`）。
- `mw-hamlet` 决定自然小村的选址与布局并给出生成阶段，只依赖种子与高度来源；单机（`client/play/src/hamlets.rs`）和服务端（`network/src/authority/hamlets.rs`）在默认预设上接入，村民住进去和交易归各宿主与 `mw-village`。
- `mw-expedition` 是废城探险的规则库与第一张固定地图（工程单缺口、积水排出、维修间物资、地图坐标与生成阶段），设计见 `docs/design/world/expedition-first-map.md`。
- `mw-fluidfield` 是地下流体田的规则（`mw-worldgen` 另有 `FluidMarkerStage`，在轻质气体田和水田的地表放气孔与泉眼标记，原油田没有标记）：`Field` 是一块田（流体名、初始储量、基础产率），`FieldMap` 说明哪里有田，`cycle` 与 `Ledger` 按周期结算产量和储量（产量随储量降到维持产量后不再枯竭，停抽后缓慢恢复），`LedgerSave` 把储量接到 `mw-save`。它只依赖 `mw-save`，机器包不依赖它；会话层把 `Ledger::draw` 的结果当作抽取设备的产出。`mw-worldgen` 的 `LatticeFields` 按种子实现 `FieldMap`（48×48 田格，边界经噪声扭曲）。 `mw-mod-fluidfield` 的 `Wells` 是接缝：实现 `mw_machine::SourceGate`，按机器所在的柱查田，每台设备每 10 秒周期结算一次，批次从中取量；储量走状态存档（域 `fluid-fields`），读档用存档里的种子。
- `mw-gridstore` 用整数单位结算储能、抽水蓄能与输电，并提供读数。调用方负责拓扑和世界读写。
- `mw-machine::orders` 负责有限物资、多单、加工、运输、交期和存档校验。沿用核心配方类型，以 M0 及独立数据对照结果。M1 的三维试玩与原生回放共享这一个执行器。
- `mw-husbandry` 用共用基因组模拟蜂箱与饲养栏的繁育和产出，模拟舱只处理显式投入与周期结算。
- `mw-console-series` 将指标样本汇入有容量上限的多档时间桶，为历史曲线提供整数统计与编码。
- `mw-vault` 是库网（联网存储）的无图形核心：通道分配、存储盘与优先级存取、外部容器、隔离口和供电，规则计算只读传入的状态。内容登记使用 `mw-world`、`mw-worldgen` 与 `mw-items` 的通用接口。规则见 `docs/design/logistics/storage-network.md`。
- `mw-culture` 计算培养罐产量、实验室队列与繁育预览，复用遗传与突变定义，设备接线和界面由上层提供。
- `mw-console` 校验网页指令、角色、幂等性和操作频率。权限由调用方注入，不读取实际世界或网络。
- `mw-claims` 使用方块与区块坐标判断领地、队伍权限和个人回家点，授权结果由调用方执行；世界出生点与传送执行仍归 `mw-play::admin`，个人重生点归 `mw-play::life`。
- 单机玩家的模式与两套背包归 `mw-play::PlayerHost`，背包、体征、饮食随世界当代写入 `host-player` 状态域，桌面界面只借用当前背包；旧侧车文件开档时一次性只读导入（#1196）。
- `mw-endgame` 是终局巨构的无图形规则核心（天体解析炉等），整数毫秒推进、不读世界与电网，库存、供电和结构成形由机器层经公开类型传入，规则见 `docs/design/endgame/`。内容组规则（`endgame_cls_*` 模块）测试读内容分片，因此仅测试引用 `mw-content` 与 `serde_json`。
- `mw-keymap` 登记可绑键的动作（id、场景、建议键）并判定冲突；扩展只登记动作，物理键由玩家决定。界面与存盘由 `mw-ui` 和客户端完成。
- `mw-lab` 是实验功能的清单、开关状态和出错退回，不依赖任何项目模块；只有装配入口在 `lab` 编译开关下接入，见 `docs/design/foundation/tech-lab.md`。
- `client/lab/occlusion`（`mw-lab-occlusion`）是遮挡剔除实验，只经 `mw_graphics::voxel::cull` 接入渲染器；桌面端在 `lab` 编译开关下装配。
- `client/lab/neural`（`mw-lab-neural`）是实验版的超分修正网络：读 `.mwnn` 权重、用计算着色器推理，只经 `mw_graphics::Upscaler` 接入（`Renderer::set_upscaler`），引擎把通用超分交给它打底；用不了时退回内置算法。桌面端在 `lab` 编译开关下装配。
- `client/horizon`（`mw-horizon`）是最高档的超远视距，经 `mw_graphics::effect` 在天空像素上追踪高度场；高度场由桌面端用 `mw_play::FarTerrain` 在后台算好喂入。
- `client/radiance`（`mw-radiance`）是最高档的光追全局光照，经 `mw_graphics::effect` 接入、用 `mw_graphics::grid` 步进；体素网格由桌面端喂入。
- `client/blastfx`（`mw-blastfx`）是最高档的爆炸烟火，经 `mw_graphics::effect` 接入，在显卡上推演一片格数固定的热气流；爆炸事件、引信和方块查询由桌面端的 `blast_view` 喂入，碎块和镜头震动也在那里。
- `client/lab/reconstruction`（`mw-lab-reconstruction`）只做[离屏训练和画质评测](client/lab/reconstruction/README.md)。图形后端通过 `training-capture` 导出只读像素，桌面端可选 `reconstruction` 只用于复用验收景观，训练工具不进游戏和服务端。
- `mw-gates` 处理区域通行资格、门网络与封闭领域规则，只返回通行结果和状态变化，世界转移由调用者完成。试验地块的分配记录也在此。
- `mw-gear` 是组装工具的无图形核心：材料表、部件、耐久/效率/硬度公式、破坏时间、损坏修复与浇铸熔池记账，不依赖任何其他项目模块，规则见 `docs/design/tools/modular-tools.md`。
- `mw-research` 从数据构建研究图，计算解锁条件与能级成长，进度独立保存，不访问机器和世界。
- `mw-endgame` 是终局巨构的无图形规则核心（天体解析炉等），整数毫秒推进、不读世界与电网，库存、供电和结构成形由机器层经公开类型传入，规则见 `docs/design/endgame/`。内容组规则（`endgame_cls_*` 模块）测试读内容分片，因此仅测试引用 `mw-content` 与 `serde_json`。
- `mw-endgame-grid` 把 `mw-endgame` 的规则接到电网：解析炉、催化熔炉、微粒收集器是 `PowerClient`（满额拿到电才走进度，字节快照由上层按方块位置存档），储能塔是电网里的一个 `Store`（加层、拆层保护、充满/耗尽时刻）。只依赖 `mw-endgame` 与 `mw-power`，不读世界。
- `mw-vault-site` 把库网接进世界：从方块事件记下线缆、控制核和设备的摆放，交给 `mw-vault` 算通道并按位置给出结果，保管盘架里的盘并编成按名称记物品的字节。不含窗口、输入和存档文件格式。
- `mw-survey` 维护勘探记录、知识等级、探测器扫描、勘测卷、已见区块集合与只读查询，按存档接口持久化，不依赖 `mw-world` 或地图绘制；聊天坐标解析与地表瓦片缓存归 `mw-map`，个人路标与死亡点归 `mw-mod-waypoints`。
- `mw-enchant` 是铭刻附魔纯规则库：24 条常规与 5 条禁忌词条目录、8 组共鸣判定、有界 323 格环境共鸣阵扫描、SplitMix64 三路线预览生成、融合/拓印/祛魔计划校验、`ench.v1` 编解码与只读外部加值钩子。零项目依赖、零外部依赖，纯整数运算，不依赖 `mw-magic`。
- `mw-items` 提供物品、背包、合成格和配方的数据模型。初始目录为空，注册表只解析宿主给出的内容，存档只写字符串标识。薄接入 `mw-enchant`（`ench.v1` 与 `PlayerProgress`）。
- `mw-sandbox` 单独提供基础物品、手工和熔炼配方、建材与家具，仅依赖 `mw-items` 和 `mw-world`。基础沙盒可以独立装配。
- `mw-content::default_items` 是当前试玩的完整装配入口，依次追加基础沙盒、区域、工厂及库网声明。宿主和界面用同一顺序生成编号。
- `mw-ui` 把输入事件转成与渲染器无关的绘制命令和界面动作，覆盖快捷栏、背包、机器界面框架、配方查询、暂停菜单与设置。它和 `mw-items` 都不依赖窗口或图形库。设备只实现 `MachineModel` 即可接入机器界面。
- `mw-rites` 处理仪式、注入、生质祭坛和超限规则。通过定长整数向量与谐质内核交换数据，不直接引用内核。
- `mw-board` 按团队推进需求的认领和交付状态，调用方处理实际库存与访问授权。
- `mw-diet` 管理饮食记录、营养、多样性、菜品和厨房加工规则，库存与玩家状态通过输入和结果传递。
- `mw-machine-ui` 把 `mw-machine` 的机器接成 `mw-ui` 的机器界面：打开时把按物品计数的库存摆成格子，界面操作后把差额写回机器，机器放不下的退还给玩家。物品编号与物品注册表的 `ItemId` 数值一致。
- `mw-combat` 加载生物定义，用整数规则处理战斗、掉落和生物行为，世界状态由调用方提供。
- `mw-telemetry` 是运行时遥测：帧时间环、分段耗时、计数器、日志环、CPU 与显卡等系统参数、卡顿检测和探针（回环地址，令牌认证，默认只读；提供 `control` 扩展接口与跨线程邮箱供 `--agent` 宿主登记控制命令）。只依赖 `mw-trace` 与 `mw-coord`；桌面客户端用 `--probe` 接入，`mw-mcp` 把探针与动态代理工具转成 MCP 工具，并管理 `mw-agent` / `mw-game --agent` 进程生命周期，见 [开发者工具](docs/guides/devtools.md)。
- `mw-trace` 是时间线录制：每线程一条无锁环形缓冲，记下每段的起止、数值和帧，卡顿时自动存成带版本号的录制文件。没打开编译特性 `record` 时打点为空。不依赖任何项目模块，由 `mw-telemetry` 重导出，见[引擎调试器](docs/design/foundation/engine-debugger.md)。
- `mw-trace-model` 把录制整理成泳道、每帧自身耗时、卡顿归因和两份对比，纯计算，只依赖 `mw-trace`。`mw-inspector`（客户端工作区）是引擎调试器窗口，与游戏分两个进程，只经录制文件和本机探针往来。
- `mw-console-alerts` 对告警做防抖、合并和免打扰处理，只返回通知计划，不连接外部渠道。
- `mw-wear` 计算背包、睡袋、夜间暗度和泛光灯的数值，物品管理、光照渲染和世界交互留给调用者。
- `mw-bench` 向调用方提供确定性回放、状态对照和性能统计。具体模拟与计时采样通过接口传入，避免绑定单一模拟器。
- `mw-demo` 通过内存传入当前操作和整数时间。场景在方块变化时搜索相连的电缆与运输管，提交连接位。设备动画只读快照。`mw-replay` 按记录执行同样的命令，最后对照交付、交期和库存。
- `mw-economy` 计算工分兑换、奖励袋、奖杯和任务引导，物品与配方引用交给注册表调用方验证。
- `mw-crashdump` 是崩溃时的本地内存转储（minidump），默认关闭，不联网、不上传，不依赖任何项目模块。宿主把它接到 `mw-telemetry` 的 panic 钩子上，桌面客户端、无头宿主和独立服务端各自启用；Linux 靠自身的辅助副本转储，宿主 `main` 最前面须调用一次 `run_helper_if_requested`，见[开发者工具](docs/guides/devtools.md)。
- `mw-runtime` 是无图形游戏底座：负责确定性并行调度、分类注册表、双缓冲事件、幂等命令账本、存档域与版本迁移、带修订号的只读快照，以及按唤醒时刻跳过空步；只依赖 `mw-coord`、`mw-save`、`mw-migrate`、可选 `mw-telemetry` 与共享工作线程池，不认识具体玩法与图形接口。
- `mw-packs` 是玩法包的宿主无关接线：`PackContent`（方块、物品配方、生物种类）与按装配计划汇总的 `PackRegistry`，`builtin()` 是内置包唯一登记处。属编排层，单机与服务端各自只做薄适配。设计见[玩法包接线接口](docs/design/foundation/pack-wiring.md)。
- `mw-factory-host` 是工厂线的宿主胶水：`Industry`（工场、井口、管线）与 `FactoryState`（加管线标签、储罐、结构、热力站点，及对应存档域与读档位置恢复）。属编排层，单机与服务端共用，规则不重写；箱子经 `ChestAccess` 接入，宿主各自适配。吸物箱的 `VacuumSite` 共用游戏时钟、区块索引和候选顺序。`workshop_vacuum` 域仅保存拍期与名单，物品留在权威容器域。两端按候选逐堆调用 `mw_actions::vacuum`，服务端将同一拍、同一只箱的变更合并为一条交接日志。窗口操作的只读视图 `FactoryView`、差量应用 `FactoryState::apply_stage` 与机器窗口内容 `MachineWindow`（联机 `MWF1` 查询的载荷，物品用稳定键）、管里在途货的画面位置 `CargoMark`（联机 `MWG1` 查询的载荷，单机直接读）也在这里，服务端的域修订与日志重放在 `network/src/authority/factory/`。不含网络与图形。`chest_sync` 是服务端箱子与物品管之间的同步，两边都没变过的箱子不看（接口 `ChestSource` 由宿主实现，依赖 `mw-logistics` 的箱子存储）；仅测试依赖 `mw-content`（登记方块与物品目录，冶炼线端到端试验 `tests/smelter_line.rs`）；编排层之间不互相依赖，所以不引 `mw-packs`。设计见[玩法包接线接口](docs/design/foundation/pack-wiring.md)块 F。载具上的机器和电网也归它管（`aboard`）：宿主给出远处坐标，用 `FactoryState::haul` 搬内容、用 `aboard_changed` 交方块变化，它不依赖载具的包。断电记录仪（`base:outage_recorder`）也在本层：记录类型取自 `mw-gridstore`（故直接依赖它），有记录仪时推进按游戏整秒切片采样，记录进域 `workshop_outage`。`circuit_link` 让机器、箱子、储罐上的信号件与开关件同 `mw-circuit` 的站点交换带时刻的消息（故直接依赖它），见[信号电路](docs/design/logistics/signal-circuit.md)。
  工厂控制器（`controllers/`）也接在本层：认控制器与控制线缆、沿线缆找容器、按工厂时钟驱动 `mw-controller`；箱子内容中途刷新的宿主（服务端）用 `defer_controllers` / `tick_controllers` 挑执行时机。
- `mw-vault-host` 是库网的宿主胶水：`VaultNet`（拓扑、盘架与盘、工艺卡、订单）及其存档域，单机与服务端共用；送料收料经 `mw-factory-host` 的机器状态。界面名称由宿主传入；玩家背包、右键交互与库网工具仍在 `mw-play`。服务端已装配并存档、推进订单（`network/src/authority/factory/vault.rs`），终端内容可经 `MWN1` 查询读取（`mw_vault_host::TerminalView`），下单撤单、背包存取、插盘取盘与写卡放卡命令已接入（`VaultOp`，经交接日志记录与重放）。
- `mw-mod-factory` 是工厂域的领域包：窗口里“放入机器、加燃料、取走成品”的意图、按空位截断的核对、守恒账（`Place::Machine`）与可编码的暂存差量，实现 `mw_runtime::action::Domain`。只依赖 `mw-runtime`；机器空位与库存由宿主经 `FactoryRead` 回答，改工厂状态在 `mw-factory-host`；宿主的视图借着工厂状态，用 `check_in` / `apply_in` 核对。设计见[工厂域](docs/design/foundation/factory-domain.md)。
- `mw-actions` 是玩家操作编排层：操作表（检查与应用顺序、守恒白名单）、多域结果合并核对（守恒、读写集冲突、修订过期）、触达与视线（复用 `mw-player` 射线）。它是玩家操作侧唯一允许聚合多个域包的编排层（位于接线模块之上，不含玩法规则，只聚合协调各域的 `check`/`apply` 与守恒/修订核对；域包与规则库不得直接或间接反向依赖它，由 `tools/foundation_rules.py` 与 `tools/check_structure.py` 强制校验）。按 `crates/mw-actions/Cargo.toml`，当前直接依赖 `glam`、`mw-items`、`mw-player`、`mw-runtime`、`mw-sandbox`、`mw-world` 以及 8 个域包：`mw-mod-containers`、`mw-mod-diet`、`mw-mod-drops`、`mw-mod-environment`、`mw-mod-factory`、`mw-mod-player`、`mw-mod-terrain`、`mw-mod-vitals`，见[领域契约](docs/design/foundation/actions-contract.md)。工厂窗口操作（放入机器、加燃料、取走成品）在 `factory` 模块，与 `life` 同一做法：组合基础视图，加工厂域，检查与应用顺序为工厂、玩家，账为纯搬运。
- `mw-mod-power` 同时提供固定负载试点和方块电网接线，把 `mw-power` 与可替换的 `mw-power-opt` 分配器登记进 `mw-runtime`。
- `mw-mod-structure` 是多方块结构与内容分片认领接线模块，把 `mw-content::shard` 冻结登记入 `mw-runtime`，并用 `mw-structure` 增量复检多方块结构成形状态与发布阶段事件。
- `mw-mod-machine` 是加工机器、熔炉与冷却架接线模块，按装配方式使用方块电网或固定电网，订阅结构成形事件，在 `mw-runtime` 中提供下单、诊断与方块位置持久化能力。
- `mw-mod-settle` 是远行离线追帧接线模块，为 `mw-runtime` 提供带预算的世界追帧、稳态周期跳过及等价性回退与觉醒进度持久化。
- `mw-filter` 是规则卡片筛选：卡片规则的文本编码，以及按调用方给出的物品属性判定放行集合。不依赖其他包。工厂宿主在设置和读档时判定，管线只查集合。设计见[可编程筛选与控制](docs/design/logistics/programmable-filters.md)。
- `mw-signal` 是信号电路的推进核心：信号线合成网、元件按 50 毫秒一步推进、忙时改为整体推进、改线只重算断开的较小一侧。只认格子和元件参数，不知道方块、世界和时间来源，无依赖。
- `mw-casting` 是砂床浇铸的规则：砂床小格子、铸模数据表、铜水流动、成色、手艺簿与存档域 `sand-casting`。不认识方块、背包和窗口，由宿主扣料发货。
- `mw-village` 是村庄经济的规则：村民行当与工厂岗位、货单、每日限量与补货、工分价格。不认识物品登记表、背包、账本和生物，由宿主核对物品并收付。
- `mw-circuit` 是信号电路的共享规则：方块名与元件设置、右键换挡、维度站点（载入与改动、外观取样、机器端口、受控方块的停机状态、存档域 `signal-circuit`）。单机客户端和服务端各接一份薄宿主，共用这里的全部规则。设计见[信号电路](docs/design/logistics/signal-circuit.md)。
- `mw-script` 是脚本筛选：在限量沙盒里用 Luau 对物品逐种判定，得到同样的放行集合。只依赖 `mw-filter` 和脚本库，只由权威端使用；脚本库编不成 `wasm32-unknown-unknown`，模拟侧的包不依赖它。
- `mw-program` 是工厂控制器的程序结构：规则卡片、句式语言和固定写法 Luau 三者互转，只做文本与结构，不读世界。只依赖 `mw-filter`。设计见[工厂控制器](docs/design/logistics/factory-controller.md)。
- `mw-controller` 是控制器的运行部分：按游戏时间执行程序，经宿主给出的容器接口搬运，带名字、暂存和存档。不认识方块和物品表。
- `mw-mod-logistics` 是物流管网、箱罐与标签接线模块，在 `mw-runtime` 中运行 `mw-logistics` 的物品与流体传输线、箱罐存储与方块标签表，并提供完整在途持久化。
- `mw-mod-fluidfield` 是地下流体田与恢复账本接线模块，在 `mw-runtime` 中维护流体田开采衰减、停抽恢复与 `FluidDrawn` 事件。
- `mw-mod-drops` 是世界掉落物物理、合并与拾取接线模块，在 `mw-runtime` 中驱动掉落物重力沉降、堆叠合并、玩家靠近拾取与 `DropCollected` 事件；v2 另实现 `mw_runtime::action::Domain`（`Spawn`/`Scatter`/`Take{id}`，物品以稳定键加完整数据表示，地形由宿主给出，`base:drops` v2 存档读得旧版），依赖 `mw-items` 取堆叠上限与键。宿主可选按绝对游戏时间划分的 64 Hz 物理步，支持在世界刻之间按吸取时刻取样。规则库 `mw-drops` 对大量掉落按连续 64 堆的位图粗筛，再按原数组顺序核对距离和完整物品数据。
- `mw-mod-player` 是玩家域接线模块（背包段），在 `mw-runtime` 中管理两套背包、模式、选中格、权威位姿与个人重生点，实现领域契约 `Domain`，提供 `PlayerRead`、`PlayerStage` 与不可失败的 `commit`。
- `mw-mod-actors` 是基础生物域的领域契约实现（系统 `base:actors` v1），复用 `mw-runtime` 导出的 `ActorBook`，管理编号、种类名称映射、位姿、停放桶、移动余数与推进时刻。意图为生成、移除、推进（附已加载区块，任意切分结果一致）、停放与唤醒；`check` 钉实体或整个域且账为空，`commit` 不可失败并把生命周期事件入队，下一刻发出；`encode_group`、`decode_group` 与单机 `actors`、`actor_names`、`actor_clock` 三个 v1 域逐字节一致。玩法包只经命令生成或移除，`ActorsSnapshot` 供联机发布方只读使用。另有宿主操作 `SpawnWith`（覆盖个体留存策略）、`SetPose`、`SetNextTurn` 与 `Resume`（维度停放后把时钟抬到当下，不推进），单机 `mw-play` 与实时权威服务端（`network/src/authority/wildlife`）都已切换为经这些操作独占写台账（#1198）。
- `mw-mod-vault` 是库网、盘架、存储介质与访问权限接线模块，在 `mw-runtime` 中管理通道拓扑、盘架插拔、优先存取、`VaultChanged` 事件与容灾守恒。
- `mw-mod-thermal` 是锅炉、汽轮机、燃料与可再生发电接线模块，在 `mw-runtime` 中推进锅炉升温产汽、汽轮机发电与转子磨损、风光可再生发电及 `ThermalGenerated` 事件。
- `mw-mod-seaport` 是港口的接线模块（见 #2130）：在世界里认出码头调度台和岸桥，同一个航线号的两座调度台通航，岸桥归最近的调度台管、要靠水才能用；货经 `DockIo` 进出，电由宿主按需求结算后告知。规则归 `mw-sea-lane`，由 `mw-factory-host` 接入。
- `mw-mod-plant` 是巨型工厂厂房的接线模块（见 #1531）：按宿主给的方块对照表认出终端、外壳、设备与出入口，串起 `mw-enclosure`、`mw-plant-hall`、`mw-plant-line`，实物经 `HallIo` 进出、电力由宿主结算，按终端位置存内部游程与边界摘要。固体货在口与设备之间走一段才入账，在途车次只由游戏时间决定（`PlantSite::trips`、`carts`），厂内备料有上限，设备只在所属种类的厂房里算数；由 `mw-factory-host` 接入（`src/plants/` 每座工厂一个数据文件，加一座工厂只加一个文件和一行登记），画面数据是它的 `CartMark`，随 `MWG1` 查询一起下发。
- `mw-mod-powerplant` 是大型多方块发电设备（大型焚烧炉等）的接线模块：结构蓝图在 `mw-structure::power_plants`，成形后这里按游戏时间运转，把每个能量口经 `mw_machine::Factory::set_site_terminals` 登记成电网发电源，口是普通工场机器（管线照常接），存档按控制器位置记设备状态与发电缓冲。不依赖 `mw-runtime` 与其他接线模块，由 `mw-factory-host` 在结构识别之后驱动，单机与服务端共用。
- `mw-mod-storage` 是储能结构的接线模块：储能阵列（蓝图 `mw-structure::array_blueprint`）与抽水蓄能站（控制器挨着抽水、水轮机组，正上方 64 格内的水作上水库，只读世界）。抽水蓄能的账用 `mw-gridstore::Station`，抽水机组登记为只收免费余电的小储能、水轮机组登记为优先级 2 的电源，存档域 `workshop_pumped`；单机与服务端经 `mw-factory-host::FactoryState` 接入。
- `mw-mod-endgame-site` 是终局设备在工场里的站点接线模块，目前接微粒收集器、分层储能塔、天体解析炉与小型催化熔炉。收集器：收集器方块同时是一台无配方的单格机器（输出缓冲供管线与窗口）和电网里的五档负载端子（零容量储能当锚点，与大型发电设备的负载口同法），每个收集单元 `mw-endgame-grid::CollectorUnit` 满额拿到电才走进度，产出由 `mw-factory-host` 在每次推进之后搬进机器输出缓冲，缓冲满了单元攒到上限就停止申请电，存档按方块位置记单元并推进到存档时刻。只依赖 `mw-endgame`、`mw-endgame-grid`、`mw-machine`、`mw-power`、`mw-structure`、`mw-world` 与 `mw-runtime`（清单），不引用宿主与别的接线模块；单机与服务端两个驱动入口都经 `mw-factory-host::FactoryState` 接入。另接分层储能塔（`VaultSite`）：核心成形（蓝图 `mw-structure::vault_blueprint`，布局暂定）后第一个能量口登记成电网储能，容量取 `mw-endgame::vault_tower` 的层数公式，缺稳定器或拆层致存量超容时停止输入输出、存量按核心位置保留，存档进域 `workshop_vault_tower`；这里没有用 `mw-endgame-grid::TowerSite`，因为工场的电网端子由 `Factory` 统一管理。另接天体解析炉（`ResolverSite`）：结构等级三至七各一张蓝图（`mw-structure::resolver_blueprint`，布局暂定），成形后每炉一台 `mw-endgame-grid::ResolverUnit`；样本、产物、工质进出四个口是普通工场机器（解析炉只持弱句柄），能量口是零容量端子，功率在多个能量口间均分；开工要同时备齐样本、20,000 毫升轻质工质气体与高温工质出口 16,000 毫升空位，产物没出清不开下一批；样本产出表暂定且各级共用，样本物品还没有生存获取途径；存档按控制器位置记单元与未搬出的产物（域 `workshop_resolver`）。催化熔炉与恒星熔炉尚未接线。另接批量钻机（`DrillSite`）：钻机放在矿根正上方，按该矿根的成分用 `mw-oredist::BulkDrill` 整批结算，满额供电才走进度，产出攒在站点里、由宿主搬进机器输出缓冲；矿脉成分由 `mw-factory-host` 按 `mw-worldgen` 默认矿床表给出，不挖方块；存档域 `workshop_bulk_drill`。因此本模块还依赖 `mw-oredist`，`mw-factory-host` 还依赖 `mw-worldgen`。另接并行熔炉（`BulkFurnaceSite`）：控制器本身是熔炉机器，3×3×3 机壳（`mw-structure::bulk_furnace_blueprint`，普通版外形，巨构版另做）成形时用 `Machine::set_bulk` 让它一批吞 4096、32768 或 262144 份（暂定），工时与功率按一份算，推进开销不随数量增长；存档域 `workshop_bulk_furnace` 只记成形的控制器与档位。终局分档提量在 `mw-content` 的 `endgame_scale`：储能塔核心、七级解析炉控制器、熔星炉控制器的单件总原料约为 1 亿、10 亿、100 亿块矿（暂定）；机器定义可带 `bulk`，致密压缩机一批并 64 份。
- `mw-mod-gridstore` 是储能柜、抽水蓄能与输电接线模块，在 `mw-runtime` 中运行储能充放调度、水头调峰、输电容量校验、电力仪表计量与 `GridStoreDispatched` 事件。
- `mw-mod-research` 是研究解锁图与能级成长接线模块，在 `mw-runtime` 中托管研究拓扑加载、研究台队列与样品扣料、算力按刻推进、能级门禁校验及 `ResearchUnlocked` 事件。
- `mw-mod-diet` 是饮食与厨房协同接线模块，在 `mw-runtime` 中驱动玩家饥饿与四类营养时间衰减、菜品多样性阶梯加成、本地厨房原子规划扣料与 `MealEaten`/`DishCooked` 事件。
- `mw-mod-gear` 是组装工具、扩展背包与夜间照明接线模块，在 `mw-runtime` 中管理工具锻造与磨损修复、背包扩容过滤吸附、泛光灯能耗积分与暗度档位切换及 `ToolEvent` 事件。
- `mw-mod-containers` 是箱子与遗物箱领域包，实现 `mw_runtime::action::Domain`：槽位转移、整箱清空、遗物放入，以 `base:chests` v3 编码持久化，容器是否存在由编排层传入，不读地形。箱罐放置者与授权名单独立持久化，管线按接入面查授权位。手动弃置复用 `mw-logistics` 规则，撤销记录按坐标保存在独立的 `disposals` 域，与玩家变更共用交接日志。
- `mw-mod-terrain` 是地形域的领域契约实现（状态域 `base:terrain` v1），唯一写格子：放置、移除、木门两半一并切换，`BreakSpec` 给出硬度、工具门槛、掉落表与容器种类。只通过宿主实现的 `TerrainRead`/`TerrainWrite` 访问区块，`check`/`apply` 为纯函数，`commit` 推进区块修订且不可失败；v1 编码与旧服务端 `TerrainSystem` 逐字节一致。方块与物品的名字对应、掉落表在 `mw-sandbox::mapping`。旧 `TerrainSystem` 暂留，由接线 PR 删除。
- `mw-mod-vitals` 是玩家体征领域包，实现 `mw_runtime::action::Domain`：伤害、回复、按游戏毫秒固定步长的时间推进（溺水、熔岩、自然回复，任意切分结果一致）、重生与创造免伤，死亡产生按玩家单调递增的死亡序号供 `mw-actions` 编排遗物；规则全部来自 `mw-vitals`，以 `base:vitals` v1 编码持久化，并可导入旧 `vitals.txt`。
- `mw-mod-blast` 是引信与冲击波的爆炸域（状态域 `base_blast` v1，每个维度一份）：保存点着的炸药、到期步和没传完的波，固定步长 50 ms，一次推进至多 4 步，每步至多起爆 4096 个、处理 8192 格，欠下的顺延，结果与帧率和推进切法无关。相距不远的炸药同时起爆时合成一股波，强度按附近炸药数的立方根增长；波按剩余强度由强到弱传播，绕过挡住的地方，机器、容器、管线和不可破坏的方块完全挡波且炸不坏。只经宿主实现的 `BlastRead` 读格子，不写格子：`BlastState::advance` 逐步返回起爆与炸掉的位置，由宿主核对当下的方块后成批写入；`expose` 给出某个位置受到的强度与方向，供宿主结算伤害，结算完调用 `close_round`；波经过的区块没加载时整个停下等，至多 5 秒；`Spoils` 把留下的四分之一掉落合成几堆。单机 `mw-play` 在有东西炸的时候与物理按 50 ms 轮流推进，先物理后爆炸。服务端 `mw-network` 在每个固定步长里先物理后爆炸，写入经 `host_write.rs` 先落交接日志再提交，波炸不坏点火人无权改动的区块，谁能用由 `BlastAccess` 决定。信号电路把刚收到信号的炸药位置交给两边各自的点燃入口。
- `mw-mod-physics` 是流体、下落与支撑的物理域（状态域 `base:physics` v1）：保存待查队列、到期时刻和欠时，整数游戏毫秒固定步长（流体 50 ms，下落与支撑 60 ms），一次调度至多 4 个流体步、3 个下落步，按到期先后执行、同刻先流体，预算用尽把队列与欠时顺延。只经宿主实现的 `PhysicsRead` 读格子，不写格子：`PhysicsState::advance` 产出拟议的“位置 := 方块”交地形域提交；`PhysicsDomain` 以 `Advance`/`Notify` 意图接入契约，`commit` 不可失败。规则移植自 `mw-world` 的流体、重力与支撑；宿主可用 `skip_to` 跳过停放期间的冻结时间、用 `adopt_chunks` 把旧档区块按坐标并入队列。成片改动用 `notify_changed_many` 一次通知，只排真会动的格子。单机 `mw-play` 已切换为经 `advance` 推进、拟议格子经地形域提交（#1198），`f32` 累加器已删，服务端路径暂留。
- `mw-mod-environment` 是时间与天气域的领域契约实现（状态域 `base:environment` v1，载荷与单机 `environment` v1 逐字节相同），唯一写者：`Advance{until_ms}` 按 `mw-world::environment` 确定性推进天气（切段与一次推进一致）、`SetTime`、`FreezeDaylight`、`SetWeather` 与睡眠 `SkipNight`。跳夜只改太阳相位，不快进熔炉、生物或工业，全员入睡与床有效由编排层校验；全局时钟由宿主传入，每个维度实例可各持一份状态；单机 `mw-play` 已切换为经这些操作独占写环境（#1198），各维度暂共用一份。作用域为整域 `Whole`，守恒账为空，`commit` 不可失败。
- `mw-mod-economy` 是工分兑换、奖励袋与奖杯引导接线模块，在 `mw-runtime` 中托管工分账本与日限额兑换、保底奖励袋发放与防重开启、里程碑奖杯颁发及四类经济事件。`host` 模块是宿主无关的精英奖励袋账本：按词缀数与离基地距离定档，签发、开袋并从收件仓提走物品，单机经济包与服务端 `economy_state` 域共用；战斗击倒精英后经宿主通知（单机 `PackEvent`、服务端攻击提交）接入，两个接线模块互不依赖。
- `mw-mod-farm` 是田地、杂交、温室与野生植物接线模块，在 `mw-runtime` 中推进作物生长、相邻杂交、温室供给与收获，并持久化各格状态。地块按世界位置存放，灌溉、降雨和气候经 `FarmSite` 由宿主输入；单机的农耕玩法包只是它的世界侧适配器，持有水源采样和方块同步，不再保存另一份农田规则与状态。
- `mw-mod-survey` 是勘探图层接线模块，按场地键投影已发现的矿床、流体田和遗迹，并处理探测器扫描与区块可见性；个人路标归 `mw-mod-waypoints`。
- `mw-mod-claims` 是领地、队伍与个人回家点接线模块，按底座传入的身份校验访客与成员权限，旧档回家点只导入、不覆盖。
- `mw-mod-husbandry` 是蜂箱、家畜栏与生物模拟舱接线模块，共用按件预留的产物仓，停电时保留已支付的模拟周期。
- `mw-mod-culture` 是培养罐与基因实验室接线模块，共享站点仓库并分路限功率，批次输入由规则库一次扣除。
- `mw-mod-reactor` 是裂变、富集燃料与聚变接线模块，在 `mw-runtime` 中结算棋盘热量、燃料耗尽与环形机组供料。
- `mw-mod-combat` 是敌对生物、精英与守卫塔接线模块，按整秒结算伤害，命令只接受宿主算好的伤害和落点。
- `mw-mod-worldext` 是世界扩展接线模块，从 `mw-machine` 和 `mw-vault` 获取方块与矿种，宿主选定生成器版本后写入存档，已保存的区块与出生地覆盖不会被回写。遗迹罗盘与档案柜命令也在此，档案标记由宿主转给勘探模块。
- `mw-mod-waypoints` 是个人路标簿接线模块：每个玩家一本，规则取自 `mw-items` 的地图路标模块（编号、光柱、队伍可见、指南针目标），存档域 `base:waypoints`，单机与服务端共用，不读旧版 `waypoints.txt`；个人家归领地域。规则并入了管理器的维度、启用、颜色、图标与死亡点（每维度留最近 3 个），`WaypointsSnapshot` 不依赖运行时，单机桌面经 `PlayerView` 按名字读写、服务端经 `/waypoint` 命令由服务端裁决，两边都把状态写进存档域 `waypoints_state`。桌面旧的 `waypoints.txt` 与 `mw-map::Waypoints` 已删除，不迁移。
- `mw-mod-blocks` 是方块状态与形状接线模块：门、活板、栅栏门、推拉门、卷帘、布帘的开合换编号（关状态沿用占位编号，“开”状态末尾追加），规则取自 `mw-items` 的动画门模块，形状由资源包 `parts` 给出，宝库谜题（`puzzles`）同样用编号记状态：电路板导线转向换 `_r1` 到 `_r3`、谜题灯通电换 `_lit`，裂纹墙顶地带镐凿开；数独、序列记忆、排查需要窗口，暂未接。实用方块（`utility`）接了升降台（同纵列跳跃上行、潜行下行）、弹跳垫（免坠落伤害并弹起）与门铃。无存档域。
- `mw-mod-camera` 是监控探头站点模块（设计见 `docs/design/web/cctv.md`）：朝向、8/16/32 格三档视距、名称、通电与最后画面时刻、被破坏时的拆除回执；设置文本 `camera:` 走统一的设置命令，由 `mw-factory-host` 的站点宿主托管（单机与服务端同一份）。只管探头自己的状态，不读世界、不渲染；视体内容的帧编码见 `mw-camera`。
- `mw-command` 是指挥台的俯视指挥规则库：镜头（平移、旋转、缩放、正俯视）、屏幕射线、框选区域与标记；不读世界、不画画面、不认按键，桌面客户端负责输入和绘制。指挥台方块随方块状态包装配。
- `mw-crew` 是指挥台的工程单位：把框选区域变成逐格任务，调度飞行机和地面工程车（工程车用 `mw-pathfind` 在地面上寻路），挖填由宿主实现接口落地；材料与产出走工程仓箱子。联机时客户端只发 `Order`，由服务端 `mw-network`（`exec_crew.rs` 核对下令，`wildlife/crew.rs` 推进）在物理和爆炸之后按世界步长施工：每一格动手时按下令者的编辑权再核对，地形与工程仓的变化写进同一条交接日志；单位位置借生物分区同步广播，不进存档；没做完的任务随维度存进 `authority_crews`。按图搭建也走这里：清单由服务端按控制器算出，批次由 `mw-construct` 管，飞行机到场那一刻才从工程仓、周围箱子和库网终端扣料，和放下的方块同一条日志提交（`wildlife/crew/build.rs`）。
- `mw-construct` 是大蓝图的分帧建造队列：由结构蓝图生成逐格计划，分批扣料放置，可暂停、续建和存盘；世界与材料来源由宿主实现接口接入。
- `mw-camera` 是监控画面规则库：视野盒、领地裁剪、首帧与差量编码、64 KiB 单帧上限；不依赖世界，方块由调用方按坐标给出。
- 网关的监控：宿主实现 `CameraProvider`（账户能看哪些探头）并向 `CameraHub` 送画面；同一探头每帧只编码一次，经 WebSocket 发二进制帧给网页 `#/camera`，没人看的探头不采样。打开画面记一行 `camera-audit.log`。`mw-console-server --demo-camera` 可不开游戏试页面。网页图集由 `tools/build_camera_atlas.py` 从默认材质包生成。
- `mw-mod-expedition` 是废城地图的接线模块：安全站登记台、泵站控制台、维修间物资柜三种站点；点灯与开闸走站点的世界请求，由宿主执行。
- `mw-mod-gates` 是区域通行、货运门与封印区接线模块，门端点的能量、发送槽与接收空间由宿主交接。
- `mw-mod-magic` 是成分锅与外围仪式接线模块，物品成分、配方与摆放由宿主校验，玩家不直接填写配方。
- `mw-mod-endgame` 是终局设备接线模块，处理采集、解析、催化与塔层数，满功率只结算一次。
- `mw-mod-automation` 是库存预警与路线查询接线模块，只执行本站通知，不以客户端身份下单或改变别处机器。 与真实物流绑定的调度台共用一张 `Lanes` 运输图，线路增减才重建，余量变化不影响一包能否放进时沿用上次路线；图由宿主经 `Sites::observing` 的读取函数持有，不进存档。
- `mw-mod-chronicle` 是基地年表与只读外部通道接线模块，按基地号与投递号去重，外部身份只能做授权的只读查询。
- `apps/mw-pack-host` 只依赖 `mw-runtime`。单机与独立服务端共用当前选择的记录键和世界配置分组。包清单不在此处：它们由 `mw-packs::builtin()` 从各 `mw-mod-*::MANIFEST` 生成，单机 `pack_manifests_for`、服务端握手清单和 `mw-headless` 按模块标识选清单都取自同一注册表。存档只记包标识与版本，沿用历史取值，所以旧档照读；清单里的 `domains` 是模块登记标识，不是写盘域名。按包标识和版本恢复装配，不要求纯底座编译选装模拟。
- `apps/mw-relayd` 是中继程序：`serve` 在有公网 IP 的机器上转发，`join` 在开服机器上把游戏服务端挂上去。只依赖 `mw-relay`。
- `apps/mw-headless` 是无窗口运行器，按种子或存档与命令日志推进世界并输出状态摘要与分段耗时。可选加载全套玩法、内容分片及并发对照基准。共网基准直接调用 `mw-machine` 的工厂推进与 `mw-power` 的流量分配。宿主按给定线程预算分发页任务，规则库不创建线程。
- `mw-runtime::World` 调度持有独立存档域的系统。组合入口声明跨域命令校验和联合结算。发电与加工只在一次结算中借用同一个电网，非整步操作先在候选状态上补齐旧拓扑的时间。被拒绝的操作不改动库存与时钟。读取上游快照的站点在声明过的写者之后运行。
- `mw-runtime::local::LocalWorld` 持有单机工场、时钟、阶段表和命令账本，每帧临时借入桌面地形和玩家。每帧先用 `preview_interval` 只读取得本帧的毫秒区间，生物、玩家计时器和玩法包共用该区间。交互钩子读帧初时刻，`step_ctx` 读帧末时刻。只有 `advance` 结转不足一毫秒的纳秒余量。原有设备域继续保存物品和在制，`runtime_local` 保存时钟余量和回执。旧档中已超前的生物保持已达时刻，等游戏时钟追上后再推进。图形、音效、窗口、输入设备和桌面资源只能由客户端引入。
- `mw-network` 在授权与视距检查后按需读取区块，确认缺失才调用 `mw-worldgen`。生成工作由后台线程执行，模拟线程安装并发布区块与掉落物。无窗口控制台只读授权年表，外投目录与命令权限范围见[玩法装配](docs/guides/wiring.md)。
- 单人和远程共用命令、版本、序号与快照语义。单人直接通过内存交互，不需要开放监听端口。远程传输处理可靠交付、过期快照和带宽限制。

## 连接与世界状态

远程联机始终加密。默认优先 QUIC，遇到 UDP 不通时可改用 TCP 加 TLS 1.3。两条路径共用同一服务器身份与验证策略。身份验证失败时停止连接，禁止改用明文、忽略证书错误或自动信任新密钥。即使服务器允许离线账号，这些规则也不变。私人邀请、首次确认和公共证书的验证方法见[部署决策](docs/decisions/0002-runtime.md)。

连接成功后再建立游戏会话。多个候选连接只能选用一条提交命令。断线时世界由服务端继续推进，客户端暂停提交操作。恢复会话后，按服务端确认的版本补发差量，必要时重新获取完整快照。

下单和取货必须等到安全握手和会话验证完成。服务端按玩家与操作编号核对请求，将处理结果与库存变更一起保存。若扣料后确认消息丢失，重试同一请求应返回原结果，不能再次扣料。同一编号携带不同内容时拒绝执行。

## 如何判断实现符合约定

单人和独立服务端重放同一批命令，在相同游戏时刻比较库存、在途、在制、交付、订单交期与状态摘要。独立服务端在没有显示设备和游戏客户端资产的环境启动，验证连接、断线、保存、退出和恢复。运行目标与优先级见[部署决策](docs/decisions/0002-runtime.md)。

## 原生桌面客户端

[决策 0003 的五条架构原则](docs/decisions/0003-native-client.md)约束核心依赖、项目数据、显存管理、对外接口和独立回退。客户端入口组合运行框架与图形后端。两者通过项目定义的数据交换场景信息，更换任一侧都应保留另一侧、世界存档和生产结果。

桌面试玩使用独立的 `client` 工作区。窗口入口接收键鼠操作，单人会话持有唯一可写世界。角色按每秒 120 步移动，视角按鼠标增量更新，绘制在相邻位置间插值。工业时钟按整数毫秒累计，不受移动步长或观察频率约束。

- `mw-scene` 默认只提供场景数据结构与体素网格接口，不依赖 `mw-machine`。启用可选特性 `workshop` 后才装配旧固定工场方块、碰撞、线路、版本化存档和只读场景描述（经 `mw-machine::orders`）。场景实例使用世界坐标和颜色，不携带设备句柄。
- `mw-scene::voxel` 定义区块网格格式（20 字节顶点：局部坐标、面、以方块为单位的贴图坐标 u 与 v（合并面按方块重复，采样器为重复寻址；水的顶面改放流向，即沿 x、z 每秒流几格，带符号，满值 1.6 格）、纹理层、方块光、天光、环境遮蔽、标志位，小端）、视锥剔除、昼夜与天空参数以及环境遮蔽和平滑光照函数，不含图形库类型。任何网格生成器只要产出 `ChunkMesh` 即可接入。`voxel::world_mesh` 把 `mw-world` 的区块网格逐字段转换为 `ChunkMesh`（面序、AO 方向和标志位数值一致），并从注册表列出可见方块的名称与六面纹理槽位，供材质包生成纹理数组。
- `mw-graphics::voxel` 按修订号上传区块网格，按视锥剔除后先画不透明区块、再由远到近画半透明区块，并绘制天空与雾。着色器来自资源包目录：`voxel.wgsl` 为基础档（顶点光照、环境遮蔽、雾），`voxel_high.wgsl` 为高档入口，另需 `shadow_vs` 与第 3 组绑定。内置高档提供太阳阴影（单张 2048 贴图，随视点按纹素对齐，PCF 柔化）、沿视线步进的体积光束和水面菲涅尔天空反射。设置选择档位后，只有高档才创建阴影贴图并绘制阴影通道，基础档无额外开销。缺文件、缺入口函数或校验失败时回落到内置基础档。入口函数与绑定约定见内置 `voxel.wgsl` 开头。
- 场景与界面分开定分辨率：`Renderer::set_quality` 接收 `Quality`（渲染比例、时域超分、锐化），场景画进 `targets` 的贴图再放大到窗口，界面最后按原生分辨率叠加。默认画质直接画到窗口，没有中间画面。`view` 提供抖动相机和上一帧的重投影，`motion` 写每像素运动信息（单位是整幅画面的宽高，指向上一帧，不含抖动），`upscale` 的 `Upscaler` 接口收这些输入产出窗口尺寸的画面，换别的超分实现只需实现它。时域超分的通用算法在 Vulkan 上用 `wgpu-ffx`，在 macOS 13 及以上用系统自带的 MetalFX 时域与空间超分（含同命令缓冲锐化与自动曝光，已在 Apple 芯片真机验证；macOS 26+ 另提供可选 `MTLFXFrameInterpolator` 插帧，设 `MW_METALFX_FRAMEGEN=1` 启用）。自研算法 `upscale/own` 只用普通绘制，DX12、Metal、Vulkan 都能跑：设置里可选，通用算法用不了时自动顶上。Windows 的 Vulkan 上还可选 XeSS-SR：库文件不随仓库和构建分发，由玩家放到程序旁边，`upscale/xess` 在运行时载入；它要的设备扩展只能在创建设备时打开，所以算法由 `Renderer::window` 的参数决定，改了要重启。库缺失、显卡不支持或中途失败时改用通用算法，原因由 `upscale_refused` 返回。管线在后台编译，编好前和启用失败时用普通放大，原因由 `render_size` 返回。通道顺序与后处理插入点见 `scene.rs` 开头。
- 材质包运行时加载：`mw-scene::voxel::resource` 解析 `pack.json` 与 `blocks.json`，纯数据；`mw-graphics::voxel::pack_load` 读取一个或多个包目录（后面的包覆盖前面），按注册表的纹理槽位生成纹理数组，每个槽位一层。叠加层与染色在加载时合成，染色先取固定温湿度一点。缺失的贴图显示洋红黑格并记入日志。选用纹理数组而不是打包图集，层之间天然不会串色，也无需边距；`environment.json`、动画帧选择与热重载尚未接入。
- `mw-desktop` 组合窗口、界面、存档文件与会话。初始地形和工场模型可并行生成或串行重建。运行中按修订号重建工场，动画只读生产快照。小场景尚未拆分为异步区块任务。
- `mw-local-host` 是单人世界的本地宿主：在本进程里开一个权威服务，拿着存档锁和房主票据，管推进线程、自动存档、暂停和退出，本机客户端经 `mw-net` 连上去。退出顺序固定：断开会话、停推进、存档、等权威线程结束、备份、放开锁。它不含玩法规则，也不认识窗口；`mw-desktop` 只在开发开关打开时用它，默认仍是旧单机。
- `mw-android` 是安卓入口：解出安装包里的资源、定存档目录、建窗口循环，再调用 `mw-desktop` 库。它不含玩法和界面，`mw-desktop` 也不引用它。
- `mw-transport` 放载具的运动规则（小船：浮力、划行、转向、碰撞；矿车：沿铁轨走直线、弯道和一格坡，轨道尽头或未加载处停住；坐骑：走路、跨一格台阶、跳跃）。只读 `mw-player` 的 `VoxelView` 和自己声明的 `RailView`，不认识物品、实体、联机和渲染；未加载区块按实心，载具在加载边界停住。载具在世界里是底座生物台账的常驻个体（`base:boat`、`base:cart`、`base:mount`），放置、上下船和收回由宿主接线（`client/play/src/vehicles.rs`），乘坐中玩家身体跟随座位（`Player::set_seat`）。联机时服务端只记乘坐关系，按乘坐者通过校验的位姿挪船（`network/src/authority/exec_vehicle.rs`），划船和推车在客户端算。铁轨是沙盒方块（`mw-sandbox` 的 `rail.rs`），走向由相邻铁轨推出，不存方块状态。坐骑由野生奶畜上鞍得来（畜牧包处理上鞍并判断是否在畜栏里），取下鞍变回原牲畜。
- `mw-player` 提供第一人称手感：固定步长移动与碰撞、方块射线、挖掘进度、贴面放置和快捷栏，参数集中在 `PlayerConfig`。它只读取 `VoxelView`（`WorldView` 适配 `mw-world`），只输出挖开和放置命令，由唯一写入者执行。格子向量用 `CellVec`、连续位置取格子用 `cell_at`，宽度随 `mw-coord`。
- `mw-player` 另管创造飞行（`Body::flying`，只有 `can_fly` 为真才能进入；双击空格开关，向下飞到地面自动结束）和疾跑锁定（按一下 Ctrl 或双击前进键，直到停止前进、潜行或撞停）。移速倍率 `PlayerConfig::speed_scale` 由 `/speed` 调。格子弯在真实空间里时（大环），适配器用 `VoxelView::bend` 给出 `Bend`，走路和飞行按真实速度推进，准星沿真实直线找方块；主世界不提供，行为不变。
- `mw-chat` 是聊天框与斜杠命令的纯逻辑：消息记录、输入行编辑、命令解析与补全，不碰窗口、世界和玩家；命令表在 `spec`，解析在 `parse`，结果是 `Command` 枚举（另支持 `//` 与 `/edit` 区域体素编辑命令，由 `edit` 模块解析与补全）。`mw-sculpt` 是无头体素雕刻规则库，只依赖 `mw-world`，统一负责选区、几何、模式、遮罩、剪贴板、撤销历史与笔刷；`mw-play` 在 `sculpt/` 下适配会话与权杖/笔刷点击，桌面端在 `overlay/exec_edit.rs` 校验权限并转交执行。`mw-map` 是俯视地图的纯逻辑：`MapSource` 一列一列读世界、`MapCache` 分区域记住已探索的列、`Sweep` 排着内容可能变了、待重读的列、`render` 画成 RGBA 像素、`parse_coords` 解析聊天坐标、`OverlayMarker` 接收只读叠加投影，零依赖。桌面客户端的 `overlay` 把两者接到游戏上：`exec` 执行命令（位置与时间走 `VoxelGame`，背包与模式走 `GameUi`），`map_source` 按 `VoxelGame::frame_events` 的世界事件标记并重读列（哪些列受影响由 `mw-map-world` 判断），`map_store` 在后台线程按区域写 `map.<rx>.<rz>.bin`，`hud`、`chat_draw`、`map_draw`、`map_full` 用 egui 画 HUD、聊天和地图，`keys` 分流键盘。`VoxelGame` 的传送执行、世界出生点、种子、飞行许可在 `play/src/admin.rs`。
- `mw-audio` 是音效框架的纯逻辑，不依赖任何包、不碰声卡：`Sound`（事件）与 `Surface`（材质，按方块名猜）、`SoundTable`（资源包 `sounds.txt`：音效名到文件，找不到就退到上一级名字）、`Mixer`（总音量与分类音量、距离衰减与左右声像、水下与室内、随机音高和音量、同名 80 毫秒冷却、同类最多 4 个、总共 16 个）、`Stepper`（按走过的距离出脚步）、`synth::placeholder`（资源包没有文件时的确定性合成音）、`Backend` trait（真正出声的一层，只有记录用的 `Recorder`）。桌面 `sfx.rs` 把每帧游戏状态变化（脚步、落地、入水、挖掘、破坏、放置、受伤、死亡、进食）翻译成提示；声卡后端在 `client/audio-out`（`mw-audio-out`，rodio 的 `Speaker`，只此一处依赖 rodio；换自研混音只需另写一个 `Backend`）。开局时 `Overlay::start_audio` 读资源包 `sounds.txt` 并接声卡，打不开声卡或设了 `MW_MUTE` 就退回不出声的 `Silent`。默认包 `assets/packs/default/sounds/` 的 WAV 由 `tools/build_sounds.py` 程序合成（含材质模态共振、水泡与微颗粒合成，可整体替换）；只有爆炸声由 `tools/build_blast_sounds.py` 从公有领域录音剪出（出处见 `CREDITS.md`，原始录音不入库）。声卡后端对每个声音做低通、室内短混响和声像，全部过一个限幅器后输出。
- `mw-vitals` 是玩家生命的纯规则，不依赖任何包：`DamageSource` 伤害来源枚举、`Vitals::apply_damage` 统一的伤害入口（熔岩、战斗、命令都从这里进）、摔落、着火、溺水与氧气、窒息、虚空、自然回复，以及创造模式免伤、死亡与重生；全部用整数毫秒和整点生命，所有数值在 `VitalsConfig`。`mw-play` 的 `life.rs` 负责接到世界上：按脚下和头部的方块判断环境、落地时报摔落、生存死亡时把背包收进遗物箱（`base:chest_iron`，附近空格，放不下的留在背包里）、`VoxelGame::apply_damage`、`respawn`、`set_respawn` 是对外入口，`FrameOutput.vitals/died` 交给界面。桌面 `overlay` 的 `vitals_draw`（生命条、氧气条、死亡画面）和 `death`（聊天提示与最近三个死亡点）只读这些快照；`/kill`、`/heal`、`/spawnpoint` 在 `exec`，生命状态与重生点存在世界目录 `vitals.txt`。饥饿接 `mw-diet`：`play/src/hunger.rs` 持有饱腹条，按饮食强度预设（轻松默认无条，标准、严格有条）随游戏时间下降；物品数据的 `food` 字段声明饱足和营养类别；手持食物右键长按 1.6 秒吃掉一件；饱腹为 0 时向 `Surroundings.regen` 传假停自然回复，严格强度还禁疾跑，任何强度都不扣血；创造模式不消耗。`/diet` 查看或设置强度（只能调低，作弊或创造可调高），状态存 `diet.txt`。营养与多样性增益（`Nutrients`、`Variety`）尚未接。
- `mw-landmark` 画巨型建筑的远景：区块没载入的地方，照宿主给的整座方块清单在后台建两档粗网格，按世界区块和真方块互相让开，走多远都是完整的一座；会转的环、斜环和载具也按它的 `detail` 换档和淡出。不认识具体建筑，不读也不改世界；由 `mw-play::spaces::landmark` 接入，加一种建筑只在那里加名字和清单。
- `mw-space-mesh` 把附着空间里大环的方块做成弯过的网格：在多抄一圈邻居的平地副本上算遮挡和光照，再把顶点弯到环上，按空间里的位置分区块交给渲染器；方块变化只重建波及的区块。不碰图形设备，不改方块。
- `mw-stream` 围绕玩家流式加载区块：工作线程生成、算光照、生成网格，主线程只做放入世界与收取结果；输出 `StreamUpdate`（新网格与待移除的区块键），由会话层交给渲染器。区块光照在工作线程用 5×5×5 快照计算，结果与线程数无关。
- `mw-play` 是体素世界里的一局游戏：出生点、流式加载、玩家和方块编辑串成每帧一次的调用，输入是 `FrameInput`，输出是相机、网格增删和准星目标；世界里的机器由 `Industry` 管：放下方块就有机器，拆掉就还出物品（`FrameOutput.drops`），右键机器得到 `opened`，工厂随帧时间运转；不含窗口、输入设备和 GPU。`VoxelGame::open(存档目录, …)` 有存档就接着玩，没有就新建：卸载的改动区块即时写入 `mw-save`，每 30 秒和退出时落盘，玩家位置一并保存；每帧取走世界事件，避免队列累积。机器和电力方块的状态（`Industry::save_state`/`load_state`）随同一次落盘写进 `state.machines.mws`、`state.power-blocks.mws`。桌面客户端只有一个入口 `mw-game`：先进标题主菜单（`mw-ui` 的 `Title`，窗口部分在 `voxel_app/title`），选新建世界或继续游戏后开这一局，游戏里可返回标题（`--snapshot 路径` 离屏截图）。窗口循环和画面辅助在 `voxel_app`、`voxel_view`；每个世界一个存档目录，在用户数据目录的 `worlds/` 下。建局时登记晶体网络的方块，把共振晶矿和充能共振晶矿作为稀有矿团交给生成器。
- `mw-autoplay` 是自动玩家：不开窗口，只用 `mw-play` 的每帧输入和背包动作，从空手起按配方表自己排目标往后做，记下用时、点击和卡住的原因。只读世界，不发物品、不传送，别的包不依赖它。见[自动代玩](docs/guides/autoplay.md)。
- `mw-showcase` 在超平坦预设（`FLAT_PRESET`，`VoxelGame::open_with_preset` 建新世界时钉选）上搭正在运转的样板厂房、核电站厂区和大型造型，供功能试玩（`mw-trials`）现搭存档。`--vista` 把八处光影验收景观（`mw_worldgen::Vista`，每处一个预设）和样板厂区生成成存档，用法见[光影验收景观](docs/guides/lighting-vistas.md)。
- `mw-uipaint` 把 `mw-ui` 的绘制命令画成 egui 图形，并把 egui 输入事件翻译成界面事件。图标经 `IconSource` 接口提供，默认是不依赖贴图的平面图标，换材质包图标只需换实现。
- `mw-graphics` 独占默认 `wgpu` 后端的绘制设备、显存、阴影、呈现和截图。地形只上传一次，工场实例与静态阴影在修订号变化时更新。每帧更新相机、运动部件和界面。
- `mw-metal` 是遵循[决策 0003 D4](docs/decisions/0003-native-client.md)的并行原生 macOS Metal 渲染后端，与 `mw-graphics`、`wgpu` 互不引用，共享 `mw-scene` 帧描述与区块修订号，独占原生 `MTLDevice`、`CAMetalLayer`、`MTLBinaryArchive` 管线缓存以及单 `MTLCommandBuffer` 的场景、体素、MetalFX（时域/空间超分与 macOS 26+ 帧插值）和 `egui` 绘制管线。桌面端默认仍使用 `wgpu`，通过 `--backend=metal` 或 `MW_BACKEND=metal` 显式选用，去掉参数重启即可回退。
