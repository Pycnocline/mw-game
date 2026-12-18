# 模块与 crate 划分

**状态**　提案，待维护者确认。关联任务 #487。遵循 CONTRIBUTING 的依赖表规则：每个包有文档化的公开接口，依赖单向，不跨模块改内部实现。

## 原创设计

### 1. 新增包与位置

| 包 | 位置 | 允许直接引用的项目模块 | 职责 | 谁做 |
| --- | --- | --- | --- | --- |
| `mw-settle` | `crates/mw-settle` | 无 | 快进驱动 `fast_forward`、`Settleable`、休眠策略、调度器、结算摘要 | 可交实现方 |
| `mw-console` | `crates/mw-console` | 无 | 指令与视图的数据类型、角色表与 `authorize`、幂等账本、令牌桶限流、确认票据 | 可交实现方 |
| `mw-console-auth` | `crates/mw-console-auth` | 无 | 配对码与设备令牌的生成、哈希、过期与撤销（不含随机源与时钟，由调用方注入） | 可交实现方 |
| `mw-console-alerts` | `crates/mw-console-alerts` | 无 | 告警规则评估、防抖与合并、免打扰与汇总、推送载荷构造（不含网络发送） | 可交实现方 |
| `mw-board` | `crates/mw-board` | 无 | 需求板状态机、接单与超时、交接记录与留言（不含需求箱方块） | 可交实现方 |
| `mw-console-series` | `crates/mw-console-series` | 无 | 多档降采样时间序列（1 分钟、1 小时、1 天桶）、有界内存、字节编码 | 可交实现方 |
| `mw-steward` | `crates/mw-steward` | 无 | 自动管家规则的数据类型、保存时校验（环检测、预算、冷却）、按事件触发的求值 | 可交实现方 |
| `mw-bridge` | `crates/mw-bridge` | 无 | 聊天桥接的消息格式化、合并汇总、令牌桶限流、重试退避、入站命令解析（不含网络） | 可交实现方 |
| `mw-chronicle` | `crates/mw-chronicle` | 无 | 基地变更年表：事件合并、快照索引、范围查询、保留期清理、字节编码 | 可交实现方 |
| `mw-console-server` | `apps/mw-console-server` | `mw-console`、`mw-console-auth`、`mw-console-alerts`、`mw-console-series`、`mw-board`、`mw-steward`、`mw-bridge`、`mw-chronicle` | 网关进程：对外的 HTTPS 与 WebSocket、受限客户端连接游戏服务器、推送发送 | 我方 |
| 网页前端 | `web/`（独立工作区，自己的锁文件） | 无 Rust 依赖 | 单页应用与可安装的网页应用外壳；只通过网关的公开接口通信 | 我方 |

所有纯逻辑包不读世界、不读存档、不用挂钟、不用随机数（随机源与时钟由调用方以参数注入），外部依赖只允许 `serde`、`serde_json`（`mw-console-auth` 另可用 `sha2`）。每个手写源文件 ≤ 300 行、24 KiB。

### 2. 依赖方向

```
前端 ──(公开接口)──▶ mw-console-server ──▶ mw-console ─┐
                          │   │   │                      │ 都不依赖其他项目模块
                          │   │   └──▶ mw-console-alerts │
                          │   └──▶ mw-console-auth/series/board
                          ▼
            受限客户端（0002 加密通道）──▶ 游戏服务器
                                              │ 实现 Settleable 的接线在我方：
                                              ▼   mw-machine::Plant、mw-machine::orders
                                          mw-settle
```

- 网关进程**不**依赖 `mw-machine`、`mw-power`、`mw-world`：它只认识视图和指令的数据类型。机器与电网的数据怎样变成视图，在游戏服务器侧的接线层完成，接线层位于现有服务器进程，由我方实现。
- `mw-settle` 不依赖电网与机器。`mw-machine` 与 `mw-machine::orders` 对它是单向依赖（它们实现 `Settleable`），对应的 CONTRIBUTING 表行在接线 PR 中加。
- `mw-console` 不依赖 `mw-claims`：队伍关系通过 trait `TeamDirectory` 注入，接线层把 `mw-claims::Registry` 适配进去。这样领地交接 #439 和网页互不阻塞。

### 3. 同一 PR 要更新的文件（实现方每个包都要做）

- 根 `Cargo.toml` 的 `members` 与 `[workspace.dependencies]`、`Cargo.lock`。
- `CONTRIBUTING.md` 依赖表加一行。
- `ARCHITECTURE.md` 加一段说明（文字与本篇一致）。
- `tools/check_structure.py` 的 `PACKAGES` 登记，并在 `tools/test_check_structure.py` 补正常与越界样例。
- `apps/mw-console-server` 与 `web/` 由我方在接线阶段登记，不在实现方的范围内。

### 4. 公开接口摘要

各包的详细签名写在对应的交接 Issue 里，设计篇只固定名字和分工：

- `mw-settle`：`Settleable`、`fast_forward`、`Progress`、`Note`、`NoteKind`、`Policy`、`Scheduler`。见[离线结算](offline-settlement.md)第 7 节。
- `mw-console`：`ConsoleCommand`、`Envelope`、`Role`、`Scope`、`TeamDirectory`、`RoleTable`、`authorize`、`Ledger`（幂等）、`Limiter`（令牌桶）、`Tickets`（确认票据）。见[架构与接口](architecture-api.md)、[账户与权限](accounts-permissions.md)、[安全](security.md)。
- `mw-console-auth`：`PairCodes`、`Devices`、`TokenHash`、`AuthError`。
- `mw-console-alerts`：`Rule`、`Evaluator`、`QuietHours`、`Digest`、`PushPayload`。
- `mw-board`：`Board`、`Request`、`ReqState`、`BoardEvent`、`BoardError`。
- `mw-steward`：`Rule`、`Cond`、`Action`、`validate`、`Engine`。
- `mw-bridge`：`Channel`、`Outbox`、`format_alert`、`parse_inbound`、`Backoff`。
- `mw-chronicle`：`Chronicle`、`Change`、`Snapshot`、`query`、`prune`。
- `mw-console-series`：`Series`、`Bucket`、`Resolution`、`encode`、`decode`。

### 5. 存档与版本

- 网关的小存储（设备令牌哈希、推送订阅、历史曲线、审计副本）用自己的目录与版本号，与世界存档分开；纯逻辑包提供字节编码，沿用 `mw-save` 的“小端、带校验”约定但不依赖它。
- 游戏服务器侧要存的东西（角色表、需求板、幂等账本、结算至时刻、休眠标记）通过 `mw-save` 的 `Persist` 以各自的域名存取，域名：`console-roles`、`console-board`、`console-ledger`、`console-steward`、`chronicle`、`settle`。纯逻辑包只给编码与解码，由接线层实现 `Persist`。
- 所有新状态都带版本号，旧存档没有这些域时视为空。

### 6. 并行开发与交接顺序

1. `mw-settle`、`mw-console`、`mw-console-auth`、`mw-console-alerts`、`mw-board`、`mw-console-series`、`mw-steward`、`mw-bridge`、`mw-chronicle` 互不依赖，可并行交接。
2. 我方随后做接线：游戏服务器侧视图产出与指令入口、`Settleable` 实现、需求箱方块、网关进程、前端。
3. 每个交接 Issue 写明公开接口、验收样例、不许碰的模块，沿用现有交接格式。

已开的交接 Issue：#499 `mw-settle`、#500 `mw-console`、#501 `mw-console-auth`、#502 `mw-console-alerts`、#503 `mw-board`、#504 `mw-console-series`、#505 `mw-steward`、#506 `mw-bridge`、#507 `mw-chronicle`。

## 验收样例

1. 对新增的每个包运行 `python3 -B tools/check_structure.py`，依赖表与实际依赖一致；任何一个纯逻辑包引入 `mw-world`、`mw-power` 等项目依赖都会被拦截。
2. `mw-console` 在没有 `mw-claims` 的情况下编译并通过自带的测试，`TeamDirectory` 用测试替身。
3. `mw-settle` 的随机对照测试用自带的参考推进器，不引入其他项目依赖。

## 待维护者确认

1. 包名与位置，按上表。
2. 网关与前端是否放同一仓库？推荐同一仓库，前端用独立工作区，避免影响 Rust 工作区的快检。
3. 是否接受“纯逻辑包不依赖 `mw-save`，由接线层实现 `Persist`”的做法？推荐接受，它保持每包可独立开发。
