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
