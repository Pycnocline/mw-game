//! 一次调度只暴露游戏时间、只读数据和本系统的事件写端。
use crate::Registry;
use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) type Value = dyn Any + Send + Sync;
pub(crate) type Views = BTreeMap<&'static str, (u64, Box<Value>)>;

pub(crate) struct Event {
    /// 世界内单调递增的投递序号，在阶段交换时分配。系统据此只读一次。
    pub seq: u64,
    pub emitted_at: u64,
    pub source: &'static str,
    /// 值的具体类型，读取时先比较它，再做向下转型。
    pub type_id: TypeId,
    pub value: Box<Value>,
    pub read: AtomicBool,
}

/// 系统运行期间有效。事件在相邻阶段间交换，不持有货物、待办命令或回执。
pub struct Context<'a> {
    pub(crate) now: u64,
    pub(crate) seed: u64,
    pub(crate) registry: &'a Registry,
    pub(crate) reads: &'a [&'static str],
    pub(crate) views: &'a Views,
    pub(crate) incoming: &'a [Event],
    /// 本系统上次运行时已提供过的最大投递序号。
    pub(crate) seen: u64,
    pub(crate) name: &'static str,
    pub(crate) out: &'a mut Vec<Event>,
    pub(crate) dirty: bool,
    pub(crate) pool: Option<&'a rayon::ThreadPool>,
    pub(crate) hot: &'a crate::Hot,
    pub(crate) work: u64,
}

impl<'a> Context<'a> {
    /// 当前整数游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now
    }
    /// 世界种子。
    pub fn seed(&self) -> u64 {
        self.seed
    }
    /// 冻结后的内容注册表。
    pub fn registry(&self) -> &Registry {
        self.registry
    }
    /// 宿主的受控并行原语。单线程世界返回串行实现，结果必须一致。
    pub fn par(&self) -> crate::Par<'a> {
        crate::Par { pool: self.pool }
    }
    /// tick 热点检测状态。系统可据此自行给内部单元（机器、区域）计时，关闭时为空操作。
    pub fn hot(&self) -> &'a crate::Hot {
        self.hot
    }
    /// 自报本次推进的工作量（如处理的机器数），随耗时进入热点报告。
    pub fn add_work(&mut self, n: u64) {
        self.work += n;
    }
    /// 标记当前系统快照需在本批结束后刷新。
    pub fn changed(&mut self) {
        self.dirty = true;
    }
    /// 只可读取构建时声明过的快照。
    pub fn read<T: 'static>(&self, system: &str) -> Option<(u64, &T)> {
        if !self.reads.contains(&system) {
            return None;
        }
        let (rev, value) = self.views.get(system)?;
        Some((*rev, value.downcast_ref()?))
    }
    /// 发往下一阶段，同一系统内保留调用顺序。
    pub fn emit<T: Send + Sync + 'static>(&mut self, value: T) {
        self.out.push(Event {
            seq: 0,
            emitted_at: self.now,
            source: self.name,
            type_id: TypeId::of::<T>(),
            value: Box::new(value),
            read: AtomicBool::new(false),
        });
    }
    /// 按冻结的调度顺序读取先前阶段发出的通知。每个系统对每条通知最多读到一次，
    /// 读取不会影响其他系统：通知保留满一个固定步长，早阶段的订阅者在下一毫秒仍能读到。
    pub fn events<T: 'static>(&self) -> impl Iterator<Item = (&'static str, &T)> {
        let seen = self.seen;
        let wanted = TypeId::of::<T>();
        self.incoming
            .iter()
            .filter(move |e| e.seq > seen && e.type_id == wanted)
            .filter_map(|e| {
                let value = e.value.downcast_ref()?;
                e.read.store(true, Ordering::Relaxed);
                Some((e.source, value))
            })
    }
}
