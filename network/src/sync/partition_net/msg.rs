//! `MWA2` 的请求与回复结构。字节编码见 `codec.rs`（编码）与 `decode.rs`（解码）。

use crate::sync::{PartEvent, PartTracked};
use mw_world::ChunkPos;

/// 请求标记。
pub const REQUEST: &[u8; 4] = b"MWA2";
/// 协议层单次请求区块数的硬上限；服务端可以配置更小的值。
/// 请求长度 `42 + 48n` 必须不超过传输层的请求上限，见下面的编译期断言。
pub const MAX_REQUEST_CHUNKS: usize = 128;
/// 一次回复里名称表增量的字节上限；名称表更长时分多次回复下发。
pub const MAX_TABLE_BYTES: usize = 64 << 10;
/// 单个种类名称的字节上限。
pub const MAX_NAME_BYTES: usize = 255;
/// 区块记录头：坐标 12 字节加状态 1 字节，任何一条回复的最小开销（`Deferred`）。
pub const RECORD_MIN: usize = 13;
/// 为尚未处理的每个区块保留足够的空间，撤权不能被推迟。
pub const RECORD_RESERVE: usize = RECORD_MIN + 8;
/// 回复头固定开销：服务端处理序号、完整种类表长度、区块数。名称表增量另计。
pub const REPLY_HEAD: usize = 8 + 4 + 2;

const _: () = assert!(42 + 48 * MAX_REQUEST_CHUNKS <= crate::limits::MAX_REQUEST);
/// 单次回复总字节上限，与 `MWA1` 一致。
pub const MAX_REPLY_BYTES: usize = crate::sync::MAX_REPLY_BYTES;
/// 一页快照没有后续页时的偏移。
pub const NO_NEXT: u32 = u32::MAX;

/// 请求里一个区块的状态。全零表示“没有任何同步状态，请给我完整快照”。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    /// 区块。
    pub chunk: ChunkPos,
    /// 客户端持有的订阅代次，首次为 0。
    pub sub_epoch: u64,
    /// 客户端持有的区块流代次。
    pub stream_epoch: u64,
    /// 客户端已同步到的区块修订号。
    pub rev: u64,
    /// 正在接收的快照句柄，没有则为 0。
    pub snapshot: u64,
    /// 快照下一页的偏移。
    pub offset: u32,
}

impl Item {
    /// 没有任何同步状态的请求项。
    pub fn new(chunk: ChunkPos) -> Self {
        Self {
            chunk,
            sub_epoch: 0,
            stream_epoch: 0,
            rev: 0,
            snapshot: 0,
            offset: 0,
        }
    }
}

/// 种类名称表增量：从 `base_len` 起追加的名称。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableUpdate {
    /// 这些名称接在客户端已有的多少个名称之后。
    pub base_len: u32,
    /// 追加的名称。
    pub names: Vec<String>,
}

/// 整条回复：名称表增量加各区块回复。
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// 服务端在读取权威状态的同一把锁内分配的处理序号，单个服务实例内严格递增。
    pub server_seq: u64,
    /// 当前世界完整种类名称表的条目数，含本次尚未发完的部分。
    pub table_len: u32,
    /// 种类名称表增量，没有新名称时为空。
    pub table: TableUpdate,
    /// 与请求一一对应的区块回复。
    pub chunks: Vec<ChunkReply>,
}

/// 区块的处理状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 本次已处理完，有负载。
    Complete,
    /// 还没完：帧被截断、快照还有后续页，或快照末页装完后区块修订号已经往前走了，
    /// 客户端应当立即继续请求。
    Partial,
    /// 本次预算内没有处理到，下次再请求。
    Deferred,
    /// 未授权、已撤销、代次过期，或区块不存在；不作区分。
    NoAccess,
}

/// 一页快照里的实体。
pub type SnapEntity = (u64, PartTracked);

/// 区块回复的负载。
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    /// 仅有订阅信息，没有实体。`through` 及以前的订阅已失效，不能清理之后的新授权。
    Revoked {
        /// 该玩家在本区块已撤销的代次上界，从未订阅时为 0。
        through: u64,
    },
    /// 客户端已追平。
    Current {
        /// 订阅代次。
        sub_epoch: u64,
        /// 流代次。
        stream_epoch: u64,
        /// 修订号。
        rev: u64,
    },
    /// 增量帧，每帧一个区块修订号，必须连续。
    Frames {
        /// 订阅代次。
        sub_epoch: u64,
        /// 流代次。
        stream_epoch: u64,
        /// 帧：（修订号，事件）。
        frames: Vec<(u64, Vec<PartEvent>)>,
    },
    /// 一页固定版本快照。
    Snapshot {
        /// 订阅代次。
        sub_epoch: u64,
        /// 快照版本的流代次。
        stream_epoch: u64,
        /// 快照版本的修订号。
        rev: u64,
        /// 快照句柄，续页时带回。
        snapshot: u64,
        /// 本页第一个实体的偏移。
        offset: u32,
        /// 下一页偏移，[`NO_NEXT`] 表示最后一页。
        next: u32,
        /// 本页实体。
        entities: Vec<SnapEntity>,
    },
    /// 快照已过期或失效，丢弃暂存重新开始。
    Restart,
}

/// 一个区块的回复。
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkReply {
    /// 区块。
    pub chunk: ChunkPos,
    /// 状态。
    pub status: Status,
    /// 只有 `Deferred` 没有负载，`NoAccess` 仅带撤销代次。
    pub payload: Option<Payload>,
}

/// 一次回复应用后的汇总，调用方据此决定下一轮请求哪些区块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartReport {
    /// 还有种类名称需要续取。即使本次请求没有区块，也可据此继续。
    pub table_pending: bool,
    /// 区块与名称表均已追平。
    pub current: Vec<ChunkPos>,
    /// 还没完的区块（增量被截断、快照有后续页或装完后仍落后、对不上要重来），应立即再请求。
    pub more: Vec<ChunkPos>,
    /// 本次没有处理到的区块，稍后再请求。
    pub deferred: Vec<ChunkPos>,
    /// 无权访问的区块：本地实体已清理。
    pub no_access: Vec<ChunkPos>,
}

/// 一个已生成的请求：请求项、客户端已有的名称表长度和本地序号。
#[derive(Clone, Debug)]
pub struct PartRequest {
    /// 各区块请求项。
    pub items: Vec<Item>,
    /// 客户端已有的名称表长度。
    pub have_table: u32,
    /// 本地请求序号，随请求递增。
    pub seq: u64,
}
