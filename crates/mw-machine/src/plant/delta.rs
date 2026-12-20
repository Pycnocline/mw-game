//! 生产增量由公共时钟和变更页组成。每页携带锚点及到下次变更前的精确整数模型。
//! 只投影已由权威端确认的时刻，不推测未来供电、物流或续单。
mod mirror;
pub use mirror::ProductionMirror;

use super::{
    resident::{Snapshot, WIDTH},
    Plant, ProductionRow,
};
use crate::ItemId;
use mw_power::PageExecutor;
use std::sync::{Arc, Weak};

pub(super) struct Model {
    pub(super) base: ProductionRow,
    pub(super) first: u64,
    pub(super) duration: u64,
    pub(super) power: u64,
    pub(super) take: u32,
    pub(super) give: u32,
}

impl Model {
    fn at(&self, dt: u64) -> ProductionRow {
        let mut row = self.base;
        if self.power != 0 {
            row.energy_used += dt * self.power;
            if dt >= self.first {
                // 连续供电期间，每个完工点恰好又扣料开工一次。
                let n = 1 + (dt - self.first) / self.duration;
                row.next_seq += n;
                row.remaining_batches -= n;
                row.input -= (u64::from(self.take) * n) as u32;
                row.output += (u64::from(self.give) * n) as u32;
            }
        }
        row
    }
}

// 读法固定在订阅上。同一游标的两份缓冲总是持有同种表示。
enum Models {
    Ready(Vec<Model>),
    Deferred(Snapshot),
}

impl Models {
    fn len(&self) -> usize {
        match self {
            Self::Ready(rows) => rows.len(),
            Self::Deferred(snapshot) => snapshot.len(),
        }
    }
}

struct Frame {
    index: usize,
    at: u64,
    models: Models,
}

#[derive(Clone)]
enum Payload {
    Clock,
    Pages(Arc<Vec<Arc<Frame>>>),
    Plain(Arc<Vec<ProductionRow>>),
}

/// 不可变的生产更新。变更行数是重新发送的模型数，计数随时钟自然增长无需重发。
#[derive(Clone)]
pub struct ProductionDelta {
    base: u64,
    stream: Arc<()>,
    revision: u64,
    now: u64,
    reset: bool,
    payload: Payload,
}

impl ProductionDelta {
    /// 当前游标上的连续修订号。相同更新可以幂等重复应用。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 已确认的工厂时间，单位毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now
    }

    /// 更新是否为可独立恢复的完整基线。
    pub fn is_reset(&self) -> bool {
        self.reset
    }

    /// 本次替换的整页数，包含不满一页的尾部。
    pub fn changed_pages(&self) -> usize {
        match &self.payload {
            Payload::Clock => 0,
            Payload::Plain(rows) => rows.len().div_ceil(WIDTH),
            Payload::Pages(pages) => pages.len(),
        }
    }

    /// 本次替换的模型或原始计数行总数。
    pub fn changed_rows(&self) -> usize {
        match &self.payload {
            Payload::Clock => 0,
            Payload::Plain(rows) => rows.len(),
            Payload::Pages(pages) => pages.iter().map(|p| p.models.len()).sum(),
        }
    }
}

// 旧更新被订阅者留存时另开缓冲。正常消费时按变化页复用双缓冲。
struct Buffers<T> {
    current: Option<Arc<T>>,
    spare: Option<Arc<T>>,
}

impl<T> Default for Buffers<T> {
    fn default() -> Self {
        Self {
            current: None,
            spare: None,
        }
    }
}

impl<T> Buffers<T> {
    fn vacant(&mut self, create: impl FnOnce() -> T) -> Arc<T> {
        self.spare
            .take()
            .filter(|p| Arc::strong_count(p) == 1)
            .unwrap_or_else(|| Arc::new(create()))
    }

    fn publish(&mut self, value: &Arc<T>) {
        self.spare = self.current.replace(value.clone());
    }
}

#[derive(Default)]
struct Seen {
    // 弱引用保留原分配，避免旧窗口释放后地址重用误判为同一页。
    stamp: Weak<()>,
    revision: u64,
    frames: Buffers<Frame>,
}

/// 每条订阅使用独立游标。只记录观察状态，读取频率不改变机器结算。
/// 默认发布时计算计数，适合密集读取。少量点查可用 [Self::deferred]。
#[derive(Default)]
pub struct ProductionCursor {
    deferred: bool,
    stream: Arc<()>,
    revision: u64,
    now: u64,
    items: Option<(ItemId, ItemId)>,
    seen: Vec<Seen>,
    controls: Weak<()>,
    changes: Arc<Vec<Arc<Frame>>>,
    plain: Buffers<Vec<ProductionRow>>,
}

impl ProductionCursor {
    /// 创建按需计算的订阅。变更页只复制时钟并共享不可变库存，适合每次只查少量机器。
    /// 长期保留旧更新会同时保留旧的库存列。更换游标时应使用新的镜像。
    pub fn deferred() -> Self {
        Self {
            deferred: true,
            ..Self::default()
        }
    }

    /// 丢包后请求下次发布完整基线，保留修订号以拒绝迟到的旧包。
    pub fn reset(&mut self) {
        self.items = None;
    }

    /// 读取当前时刻的更新。可驻留窗口只检查每页的版本，按需投影变更页。
    /// 稀疏编号、开放写句柄、物品对不符或离开窗口时重发完整计数。
    /// 与全量读取相同，需要一致时刻时应暂停外部句柄的并发写入。
    pub fn read(
        &mut self,
        plant: &Plant,
        input: ItemId,
        output: ItemId,
        pool: &impl PageExecutor,
    ) -> ProductionDelta {
        if self.revision == u64::MAX {
            *self = Self {
                deferred: self.deferred,
                ..Self::default()
            };
        }
        let items = (input, output);
        let mut reset = self.items != Some(items) || plant.now < self.now;
        let mut changed = reset || self.now != plant.now;
        let resident = plant
            .resident
            .as_ref()
            .filter(|_| !plant.parallel.exposed());
        let clock_only =
            !reset && resident.is_some_and(|r| self.controls.as_ptr() == Arc::as_ptr(&r.controls));
        let payload = if clock_only {
            Payload::Clock
        } else if let Some(r) =
            resident.filter(|r| r.pages.iter().all(|p| p.same_items == Some(items)))
        {
            self.controls = Arc::downgrade(&r.controls);
            reset |= self.seen.len() != r.pages.len();
            self.plain = Buffers::default();
            self.seen.resize_with(r.pages.len(), Seen::default);
            let changes = if let Some(list) = Arc::get_mut(&mut self.changes) {
                list.clear();
                list
            } else {
                self.changes = Arc::default();
                Arc::get_mut(&mut self.changes).unwrap()
            };
            for (index, (page, seen)) in r.pages.iter().zip(&mut self.seen).enumerate() {
                let stamp = Arc::as_ptr(&page.stamp);
                if !reset && seen.stamp.as_ptr() == stamp && seen.revision == page.revision {
                    continue;
                }
                changes.push(seen.frames.vacant(|| Frame {
                    index,
                    at: plant.now,
                    models: if self.deferred {
                        Models::Deferred(page.snapshot())
                    } else {
                        Models::Ready(Vec::new())
                    },
                }));
            }
            let capture = |_: usize, batch: &mut [Arc<Frame>]| {
                for frame in batch {
                    let out = Arc::get_mut(frame).unwrap();
                    out.at = plant.now;
                    let page = &r.pages[out.index];
                    match &mut out.models {
                        Models::Ready(rows) => page.capture_models(r.elapsed, rows),
                        Models::Deferred(snapshot) => page.capture_clocks(r.elapsed, snapshot),
                    }
                }
            };
            if changes.len() < 8 {
                capture(0, changes);
            } else {
                pool.for_each(changes, 1, capture);
            }
            for frame in changes.iter() {
                let page = &r.pages[frame.index];
                let seen = &mut self.seen[frame.index];
                seen.stamp = Arc::downgrade(&page.stamp);
                seen.revision = page.revision;
                seen.frames.publish(frame);
            }
            reset |= changes.len() == r.pages.len();
            changed |= !changes.is_empty();
            Payload::Pages(self.changes.clone())
        } else {
            self.controls = Weak::new();
            self.seen.clear();
            if !self.changes.is_empty() {
                self.changes = Arc::default();
            }
            let mut rows = self.plain.vacant(Vec::new);
            plant.read_production_into(input, output, pool, Arc::get_mut(&mut rows).unwrap());
            changed = changed || self.plain.current.as_ref() != Some(&rows);
            if changed {
                self.plain.publish(&rows);
            } else {
                self.plain.spare = Some(rows);
            }
            reset = true;
            Payload::Plain(self.plain.current.clone().unwrap())
        };
        let base = self.revision;
        self.revision += u64::from(changed);
        self.items = Some(items);
        self.now = plant.now;
        ProductionDelta {
            base,
            stream: self.stream.clone(),
            revision: self.revision,
            now: self.now,
            reset,
            payload,
        }
    }
}
