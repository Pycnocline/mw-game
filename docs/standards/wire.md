# 线上协议与名称表约定

[决策 0006 · 标准 3 标识与名称表](ids.md) · [标准 7 快照](snapshots.md)

## 1. 线框信封与版本协商

所有 `mw-wire` 帧采用统一信封：

| 字段 | 大小 | 说明 |
| --- | --- | --- |
| 魔数 | 2 字节 | 固定为 ASCII `"MW"`（`0x4d, 0x57`） |
| 版本 | 2 字节 | 小端 `u16`，当前为 `WIRE_VERSION = 1` |
| 类型标签 | 1 字节 | 下表登记的稳定线标签，禁止直接强转枚举序号 |
| 载荷长度 | varint | 无符号变长整数，整帧总长上限 `MAX_FRAME = 1 MiB` |
| 载荷 | 变长 | 各帧类型对应的规范编码字节 |
| 校验 | 4 字节 | 覆盖头部与载荷的 CRC32 小端值 |

连接握手通过 `mw_wire::negotiate(local, remote)` 选择双方共同支持的最高版本号；接收端遇未知版本返回 `WireError::BadVersion`，遇未知标签返回 `WireError::BadKind`。

## 2. 帧标签登记表

| 线标签 | `Kind` 变体 | 用途 |
| --- | --- | --- |
| `1` | `ChunkFull` | 完整区块调色板与压缩格数据 |
| `2` | `Table` | 方块名称表（只追加） |
| `3` | `ChunkDelta` | 区块游程差量 |
| `4` | `Entity` | 场景实体增删改与位移差量 |
| `5` | `Request` | 场景请求载荷 |
| `6` | `ActorTable` | 生物种类名称表（只追加） |
| `7` | `ActorDelta` | 生物位姿与生命周期差量 |
| `8` | `Environment` | 世界环境快照 |
| `9` | `ItemTable` | 物品名称表（只追加） |

既有标签与 golden 帧字节一经发布不得改动；新消息只分配新标签。

## 3. 名称表只追加约定

方块（`Table`）、生物种类（`ActorTable`）与物品（`ItemTable`）均遵循同一契约：

- 线上协议不裸传运行期稠密句柄的含义；每个槽位必须由名称表中的稳定名称（如 `base:stone`、`base:iron`）定义。
- 名称表**只追加、不重排、不删槽**。更新载荷携带 `(base_len, names)`，接收端严格要求 `base_len == 当前已同步长度`，否则返回 `WireError::TableGap`。
- 与持久化侧对齐时可复用 `mw-runtime` 的 `NameTable` 与 `NameRemap`：旧存档槽位保持不变，新增条目追加在尾部。
- 接收端按稳定名称重映射为本地注册表句柄；本机缺失的名称返回 `None` 或报错，**绝不静默映射为 `0` 号条目**。

## 4. 场景全量与增量表规则

`mw-network::sync::Publication` 编码场景响应时按如下规则发送名称表：

- **`ChunkFull`（首帧或回退全量）**：先发 `Kind::Table(base_len = 0)`；物品表非空时再发 `Kind::ItemTable(base_len = 0)`；随后发 `ChunkFull` 与 `Entity`。
- **`ChunkDelta`（增量同步）**：仅当名称表相比基线版本有新增后缀时，才发送 `Kind::Table(base_len = old_len, suffix)` 或 `Kind::ItemTable(base_len = old_len, suffix)`；名称表未变化时**不重发任何全量表帧**。接收端在 `ChunkDelta` 模式下拒绝 `base_len = 0` 的重置表帧，确保差量续接同一份只追加表。

## 5. 掉落物实体载荷

公开场景中 `kind = DROP_ENTITY_KIND (1)` 的实体载荷为规范 8 字节小端 `[item_slot: u32, count: u32]`：

- `item_slot` 指向当前会话 `ItemTable` 中的稳定名称槽位，解码时校验 `item_slot < table_len` 与 `count > 0`。
- 若客户端调用 `Client::fetch_with_items` 传入本地物品名称顺序表，客户端会在校验通过后将 `item_slot` 映射为本地物品句柄；遇到本地未登记的物品直接拒绝整个响应。
- 若读取未附带持久化物品表的旧存档，发布端按排序后的唯一物品编号生成确定性稳定名称（如 `base:legacy_item_<id>`）并写入 `ItemTable`，避免将运行期整数裸传给客户端。

## 6. 会话幂等与权威命令

实时命令与场景拉取均需在加密通道（QUIC 或 TLS 1.3）上携带宿主签发的 32 字节票据，并附带单调非零 `OpId`：

- 服务端以 `(player, generation, op_id)` 登记请求摘要与回执；同一 `OpId` 且请求内容一致时只回放原回执，不重复执行副作用；内容不同直接拒绝。
- 权威命令中的方块等标识同样使用稳定名称（如 `"base:stone"`），由服务端按自身冻结注册表解析。
