//! 服务端分区增量历史。

use super::batch::coalesce;
use super::event::{Event, Op};
use mw_world::ChunkPos;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, VecDeque},
};

/// 每帧的固定开销（帧头与容器），按保留的事件容量另计事件槽。
const FRAME_BYTES: usize = 48;

/// 历史容量配置，均可由服务端设置。
#[derive(Clone, Copy, Debug)]
pub struct HistoryConfig {
    /// 每区块最多保留的帧数。
    pub frames_per_chunk: usize,
    /// 全服历史总字节上限。
    pub total_bytes: usize,
}
impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            frames_per_chunk: 256,
            total_bytes: 128 << 20,
        }
    }
}

/// 区块的一次发布：一个修订号对应一帧。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// 本帧到达的区块修订号。
    pub rev: u64,
    /// 本帧的事件，按发布顺序。
    pub events: Vec<Event>,
    /// 入库时按保留容量计的字节，淘汰时原数退回。
    cost: usize,
}
impl Frame {
    fn new(rev: u64, mut events: Vec<Event>) -> Self {
        events.shrink_to_fit();
        let cost = FRAME_BYTES + events.capacity() * std::mem::size_of::<Event>();
        Self { rev, events, cost }
    }
}

/// 读取结果。
#[derive(Debug, PartialEq, Eq)]
pub enum Read<'a> {
    /// 客户端已追上，没有新帧。
    Current,
    /// 从客户端修订号之后的全部增量帧。
    Frames(Vec<&'a Frame>),
    /// 区块不存在、流代次变了、或客户端落后到被淘汰的帧之前，需要完整快照。
    NeedSnapshot,
}

/// 运行指标，用于校准 128 MiB 预算。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryStats {
    /// 历史当前占用的估算字节。
    pub bytes: usize,
    /// 因字节上限被淘汰的帧数。
    pub evicted_frames: u64,
    /// 因每区块帧数上限被淘汰的帧数。
    pub trimmed_frames: u64,
}

#[derive(Debug)]
struct Stream {
    epoch: u64,
    rev: u64,
    frames: VecDeque<Frame>,
    bytes: usize,
}

/// 全服分区历史：每区块一条流，外加全服单调的发布序号。
#[derive(Debug)]
pub struct History {
    cfg: HistoryConfig,
    next_seq: u64,
    next_epoch: u64,
    streams: BTreeMap<ChunkPos, Stream>,
    /// 按占用排序的索引：（字节，Reverse(坐标)）。同占用时坐标小的排在末尾，先被淘汰，保证确定。
    by_bytes: BTreeSet<(usize, Reverse<ChunkPos>)>,
    stats: HistoryStats,
}

impl History {
    /// 创建空历史。序号与代次从 1 开始，0 保留给“尚无”。
    pub fn new(cfg: HistoryConfig) -> Self {
        Self {
            cfg,
            next_seq: 1,
            next_epoch: 1,
            streams: BTreeMap::new(),
            by_bytes: BTreeSet::new(),
            stats: HistoryStats::default(),
        }
    }

    /// 发布一批操作，整批共用一个发布序号并返回它。同一实体在同一驻留内的多次变化先归并成
    /// 最终结果（见 `batch::coalesce`）。每个区块把本批属于它的事件合成一帧，区块修订号加一。
    /// 空批不消耗序号。
    pub fn publish(&mut self, ops: &[Op]) -> Option<u64> {
        self.publish_events(ops).map(|(seq, _)| seq)
    }

    /// 同 [`History::publish`]，并返回归并后实际发布的事件（按区块、区块内保持发布顺序），
    /// 供宿主据此维护当前实体表。
    pub fn publish_events(&mut self, ops: &[Op]) -> Option<(u64, Vec<Event>)> {
        if ops.is_empty() {
            return None;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        let mut all = Vec::new();
        for (chunk, events) in coalesce(seq, ops) {
            all.extend_from_slice(&events);
            self.append(chunk, events);
        }
        self.enforce_budget();
        Some((seq, all))
    }

    /// 保证区块有一条流，返回（流代次，修订号）。没有历史的区块在这里建立空流，
    /// 这样首个快照就能带着有效的流代次，之后的增量接得上。
    pub fn ensure_stream(&mut self, chunk: ChunkPos) -> (u64, u64) {
        let epoch = &mut self.next_epoch;
        let s = self.streams.entry(chunk).or_insert_with(|| {
            let e = *epoch;
            *epoch += 1;
            Stream {
                epoch: e,
                rev: 0,
                frames: VecDeque::new(),
                bytes: 0,
            }
        });
        (s.epoch, s.rev)
    }

    fn append(&mut self, chunk: ChunkPos, events: Vec<Event>) {
        let epoch = &mut self.next_epoch;
        let s = self.streams.entry(chunk).or_insert_with(|| {
            let e = *epoch;
            *epoch += 1;
            Stream {
                epoch: e,
                rev: 0,
                frames: VecDeque::new(),
                bytes: 0,
            }
        });
        self.by_bytes.remove(&(s.bytes, Reverse(chunk)));
        s.rev += 1;
        let frame = Frame::new(s.rev, events);
        // 先裁剪再追加：队列容量不会超过每区块帧数上限，也就不会因多出的一帧而翻倍扩容。
        while s.frames.len() >= self.cfg.frames_per_chunk.max(1) {
            let f = s.frames.pop_front().expect("len > 0");
            s.bytes -= f.cost;
            self.stats.bytes -= f.cost;
            self.stats.trimmed_frames += 1;
        }
        s.bytes += frame.cost;
        self.stats.bytes += frame.cost;
        s.frames.push_back(frame);
        self.by_bytes.insert((s.bytes, Reverse(chunk)));
    }

    /// 超过全服字节上限时，反复从占用最多的区块淘汰最旧帧，直到不超限。
    /// 允许淘汰最后一帧：流的代次和修订号保留，追平的客户端得到 `Current`，落后的得到快照。
    fn enforce_budget(&mut self) {
        while self.stats.bytes > self.cfg.total_bytes {
            let Some(&(bytes, Reverse(pos))) = self.by_bytes.iter().next_back() else {
                break;
            };
            self.by_bytes.remove(&(bytes, Reverse(pos)));
            let s = self.streams.get_mut(&pos).expect("indexed stream exists");
            let f = s.frames.pop_front().expect("indexed stream has frames");
            s.bytes -= f.cost;
            self.stats.bytes -= f.cost;
            self.stats.evicted_frames += 1;
            if s.frames.is_empty() {
                // 全部淘汰后释放队列容量，否则已淘汰的区块仍占着未计费的槽位。
                s.frames = VecDeque::new();
            }
            if s.bytes > 0 {
                self.by_bytes.insert((s.bytes, Reverse(pos)));
            }
        }
    }

    /// 区块卸载：丢弃它的历史。再次发布时得到新的流代次，旧代次的读取都要求快照。
    pub fn unload(&mut self, chunk: ChunkPos) {
        if let Some(s) = self.streams.remove(&chunk) {
            self.stats.bytes -= s.bytes;
            self.by_bytes.remove(&(s.bytes, Reverse(chunk)));
        }
    }

    /// 区块当前（流代次，修订号）；没有历史时为 `None`。
    pub fn head(&self, chunk: ChunkPos) -> Option<(u64, u64)> {
        self.streams.get(&chunk).map(|s| (s.epoch, s.rev))
    }

    /// 读取某区块自 `rev` 之后的增量。`epoch` 是客户端持有的流代次。
    pub fn read(&self, chunk: ChunkPos, epoch: u64, rev: u64) -> Read<'_> {
        let Some(s) = self.streams.get(&chunk) else {
            return Read::NeedSnapshot;
        };
        if s.epoch != epoch || rev > s.rev {
            return Read::NeedSnapshot;
        }
        if rev == s.rev {
            return Read::Current;
        }
        // 最旧保留帧的修订号；客户端必须至少追到它的前一帧。
        let oldest = s.frames.front().map_or(s.rev + 1, |f| f.rev);
        if rev + 1 < oldest {
            return Read::NeedSnapshot;
        }
        Read::Frames(s.frames.iter().filter(|f| f.rev > rev).collect())
    }

    /// 当前指标。
    pub fn stats(&self) -> HistoryStats {
        self.stats
    }

    /// 下一个将分配的发布序号（用于诊断）。
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }
}

#[cfg(test)]
impl History {
    /// 测试用：某区块帧队列实际保留的槽位数。
    pub(super) fn queue_capacity(&self, chunk: ChunkPos) -> usize {
        self.streams.get(&chunk).map_or(0, |s| s.frames.capacity())
    }
}
