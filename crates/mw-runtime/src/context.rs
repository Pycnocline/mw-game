//! 一次调度只暴露游戏时间、只读数据和本系统的事件写端。
use crate::Registry;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) type Value = dyn Any + Send + Sync;
pub(crate) type Views = BTreeMap<&'static str, (u64, Box<Value>)>;

pub(crate) struct Event {
    pub emitted_at: u64,
    pub source: &'static str,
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
    pub(crate) name: &'static str,
    pub(crate) out: &'a mut Vec<Event>,
    pub(crate) dirty: bool,
    pub(crate) pool: Option<&'a rayon::ThreadPool>,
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
            emitted_at: self.now,
            source: self.name,
            value: Box::new(value),
            read: AtomicBool::new(false),
        });
    }
    /// 按冻结的调度顺序读取先前阶段发出的通知。同刻各读者共享完整序列，
    /// 已读通知在该毫秒所有阶段结束时清除，未读通知最多保留一个固定步长。
    pub fn events<T: 'static>(&self) -> impl Iterator<Item = (&'static str, &T)> {
        self.incoming.iter().filter_map(|e| {
            let value = e.value.downcast_ref()?;
            e.read.store(true, Ordering::Relaxed);
            Some((e.source, value))
        })
    }
}
