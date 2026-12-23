# 基地年表与外部投递

运行器在命令日志回放和离线结算完成后提供本机只读控制台。网页只看当前玩家获准查看的基地、每个基地最近 32 条变更和投递计数。库存按物品稳定名称查询，返回该基地已发布的库存快照。页面显示的游戏时间是本次已提交的时刻。刷新页面不会推进游戏。

## 从仓库根目录试运行

```sh
mkdir -p /tmp/mw-console-example
cd /tmp/mw-console-example
cat > events.log <<'LOG'
0 0 1 0 base:chronicle base 1 南方工场 7
0 0 2 1 base:chronicle record 1 3 5 7 base:stone
0 0 3 2 base:chronicle stock 1 base:wire 42
0 0 4 3 base:chronicle notify 1 1 lost 1
LOG
cd -
export MW_CONSOLE_PLAYER=7
export MW_CONSOLE_TOKEN="$(openssl rand -hex 32)"
cargo run --locked -p mw-headless -- --modules all --steps 60 \
  --log /tmp/mw-console-example/events.log \
  --bridge-dir /tmp/mw-console-example/outbox --console 8080
```

打开 [本机控制台](http://127.0.0.1:8080/)，输入环境变量中的令牌。在南方工场查询 `base:wire` 应得到 42。端口传 0 时由系统选取空闲端口，实际地址由运行器写到标准错误。

服主选择一个非零玩家号和 32 到 256 个可见单字节字符的随机令牌。控制台只监听本机回环地址，关闭进程后失效。令牌通过请求头发送，不放进地址或网页存储。请勿把本机接口转发到公网。

- `GET /api/chronicle` 返回授权范围内的摘要，时间和长整数以十进制字符串传递。
- `POST /api/query` 接受单行正文 `!基地 南方工场` 或 `!库存 base:wire 南方工场`。两个接口都要求 `Authorization: Bearer <令牌>`，身份由宿主指定。网页不能更新库存、改变权限或确认投递。

## 目录通道

`--bridge-dir` 与网页可以单独启用。每个世界应使用独立目录，目录消费者属于受信任的服务端。消费者只读取已发布的 `基地号-投递号.json`，按这对编号去重，并保留文件供运行器核对。正文中的 `seq` 是十进制字符串。投递需要目录所在文件系统支持硬链接。

运行器先写完临时文件并同步，再发布、确认。同号相同正文可重复确认，不同正文会报错且保留原文件。使用 `--save` 时，写入失败会在返回错误前保存未确认队列。修复目录后用 `--load` 继续，服主应在重试耗尽前处理故障。

## 静态样例

仅查看早期总览、基地页等样式时，在 `web/` 运行 `python3 -m http.server 8080`，打开 [静态预览](http://127.0.0.1:8080/?preview=1)。样例数据只在显式预览时读取。更多提案见 `docs/design/web/`。

## 网关（apps/mw-console-server）

网关是单独的进程，网页只经它取数据。它做配对登录、设备令牌、限流，并经 `ViewSource` 接口取只读视图，不写世界；指令经可选的 `CommandSink`（见文末“指令通道”）。

```sh
cargo run -p mw-console-server -- --account 1 --views web/mock/views.json --state /tmp/mw-console-state
```

启动时在标准错误打印 8 位配对码（5 分钟内有效，只能用一次），打开 `http://127.0.0.1:8088/` 填入即可。接口：`POST /api/pair`、`GET /api/overview`（`Authorization: Bearer`）、`POST /api/logout`、`GET /ws`（升级后首帧发 `{"token": "..."}`，随后收到 `view` 快照，版本变化即推送）。默认只绑定回环地址，只有明文 HTTP；对外开放须放在带 TLS 的反向代理后面。

宿主进程内嵌用法：实现 `ViewSource`，用 `Gateway::open` 与 `serve` 在回环端口上启动，用 `Gateway::issue_code` 给玩家显示配对码。尚未做：增量推送（现在每次发整份快照）、历史曲线。`--views` 的文件源仅用于样例与联调，真实视图由服务端接线层提供。

### 世界地图

网关带 `MapService` 时开放 `/api/map/...`（只读，同样要令牌）：`GET /api/map/dims`、`/api/map/{dim}/meta`、`/api/map/{dim}/tile/{level}/{tx}/{tz}`（列数据瓦片，`ETag` 加 `If-None-Match` 走 304）、`/api/map/{dim}/layer/{kind}`。WebSocket 首帧加 `"map": "<维度>"` 后，瓦片变化时收到 `{"type":"tile","dim":..,"tile":[级别,tx,tz,修订号]}`。宿主实现 `MapProvider`（按列读已加载或已落盘的地表，绝不触发生成；可选提供迷雾与图层），区块变化时调用 `MapService::invalidate_chunk`，瓦片由限速队列（默认每秒 8 块）重算。

试用：`cargo run -p mw-console-server -- --account 1 --views web/mock/views.json --demo-map`，配对后点“地图”。`--demo-map` 是合成地形，只用于联调。网页瓦片目前只缓存在内存里，离线缓存、机器与线网图层留待后续。

### 种子预览（浏览器内生成）

`python3 -B tools/build_seed_preview.py` 把 `apps/mw-seed-preview` 编成 `web/seed-preview.wasm`（不入库），在 `web/` 下 `python3 -m http.server 8080`，打开 `seed.html`，输入种子即可看地形俯视图。不需要服务端。实测数据见 `docs/design/web/browser-play.md` 的“A0 实测”。

### 单机本机网关

桌面客户端设置环境变量 `MW_WEB_CONSOLE_PORT`（0 表示系统选端口）后，进游戏时在进程内开一个只监听回环地址的网关：标准错误打印地址和 8 位配对码（5 分钟内有效，只能用一次，过期重进游戏），浏览器打开后配对，点“地图”看当前世界。游戏线程每 100 毫秒最多发布 6 个区块列的地表到共享的 `ColumnStore`，网关线程只读这份存储，不碰世界，也不让世界生成新区块。回标题或退出游戏时网关关闭，端口释放。已探索的地表每 30 秒（离开游戏时也会）写进存档目录的 `web_map.bin`，下次进同一个世界地图还在，文件损坏时从空白开始。目前总览是空的，路标图层有数据，领地图层为空，团队迷雾（#1703 的服务端部分）没做。

## 指令通道（网关）

`POST /api/command` 接收一份 `Envelope`（见 `mw-console` 的指令白名单），需要设备令牌。网关先核对信封里的账户和设备与令牌一致、操作号在 40 位内、每台设备每分钟 60 条（突发 20）、`expect` 与当前视图版本一致、角色够用，再交给宿主的 `CommandSink` 执行。同一操作号重试返回原回执，内容不同则 409。宿主拒绝的指令不记账，可用同一编号重试。宿主不提供 `CommandSink` 时该路径返回 404。给网关指定数据目录时（独立服务端如此），回执按设备保存在 `commands.bin`，保留 7 天，重启后重发仍回放原结果；不指定时（桌面单机）只存内存。自带日志的宿主可用 `Gateway::restore_command` 在恢复时补回回执。

单机已接请求桌下单：`PlaceOrder` 带请求桌坐标 `desk`，`recipe` 填物品键（只含字母、数字、下划线）。网关线程把订单排给游戏线程，游戏线程经 `route:order:<键>:<件数>` 设置行执行，与游戏内窗口同一条校验和账本。回执是游戏规则的真实结果（`not_a_desk`、`bad_item` 等），2 秒内没执行则放弃并返回 `timeout`。单机只有一个账户、队伍 1 的基地 1，且为管理角色；独立服务端的实现见 Issue #1754。`SetRecipe { at, recipe }` 经 `Industry::set_machine_recipe` 给机器锁定配方编号（`null` 回到按料自动），要操作角色。`SetTarget { item, keep_at_least, node }` 把目标落成调度节点上的维持模块，已有同物品的维持模块会被换掉；暂不支持 `keep_at_most`。它会让库存低于下限时自动下单，所以要一次性确认（见下）。

### 库网下单

指令页顶部的“库网下单”读 `GET /api/orders`：在线的终端、每个终端能做的物品和现货、订单进度。内容与游戏里终端看到的是同一份，只有正在看这一页的账户才收集。写操作仍走 `POST /api/command`：`PlaceOrder`、`SetTarget`（保持库存，要确认）、`CancelOrder` 带终端坐标 `terminal` 时发给库网，执行的是游戏内终端同一种 `VaultOp`。独立服务端按账户过滤终端：要有 `web` 权限、该区块的写授权，并通过容器锁。

## 一次性确认

宿主的 `CommandSink::risk_ctx` 说明一条指令是否有后果（例如维持目标会自动下单），`mw-console` 的 `risk` 据此判为 `Confirm` 时，`POST /api/command` 不执行，返回 `202`、`{"reason":"confirm_required","ticket":N,"valid_ms":60000}`。页面让用户确认后，用同一份信封向 `POST /api/command/confirm` 发 `{"ticket":N,"envelope":{...}}`。票据只能用一次、只认发出它的设备和同一份指令内容，60 秒后失效；每个账户一张票据表，只存内存。

## 物品与配方百科

`web/wiki/` 是纯静态的百科页面，数据由 `apps/mw-wiki` 按服务端同样的顺序装配全部内置玩法包的物品与配方后导出。生成完整站点：`cargo run -p mw-wiki -- target/wiki`，再用浏览器直接打开 `target/wiki/index.html`，不需要服务端，可离线使用。滚动版与正式版发版时由工作流生成 `mw-wiki.zip`，作为独立附件上传。
