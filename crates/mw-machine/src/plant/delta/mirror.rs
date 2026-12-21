//! 订阅者只拥有不可变数据。时钟帧不遍历模型，按需查询单行或批量展开。
use super::{Frame, Models, Payload, ProductionDelta, ProductionRow, WIDTH};
use mw_power::PageExecutor;
use std::sync::Arc;

/// 单条订阅的生产副本，不借用工厂、机器句柄或游标。
#[derive(Default)]
pub struct ProductionMirror {
    stream: Option<Arc<()>>,
    revision: u64,
    now: u64,
    pages: Vec<Arc<Frame>>,
    plain: Option<Arc<Vec<ProductionRow>>>,
}

impl ProductionMirror {
    /// 顺序应用增量。旧包、错流或缺失基线返回 false 并保持副本不变。
    /// 缺页时调用 [super::ProductionCursor::reset]，切换游标时新建副本。
    pub fn apply(&mut self, update: ProductionDelta) -> bool {
        if let Some(stream) = &self.stream {
            if !Arc::ptr_eq(stream, &update.stream) || update.revision < self.revision {
                return false;
            }
            if self.revision == update.revision {
                return true;
            }
        } else if !update.reset {
            return false;
        }
        if !update.reset && update.base != self.revision {
            return false;
        }
        match update.payload {
            Payload::Clock => {}
            Payload::Plain(rows) => {
                self.pages.clear();
                self.plain = Some(rows);
            }
            Payload::Pages(changes) if update.reset => {
                self.plain = None;
                self.pages.clone_from(&changes);
            }
            Payload::Pages(changes) => {
                for page in changes.iter() {
                    self.pages[page.index] = page.clone();
                }
            }
        }
        self.stream = Some(update.stream);
        self.revision = update.revision;
        self.now = update.now;
        true
    }

    /// 读取最近确认时刻的单台机器，未安装或已经移除时返回空。
    pub fn row(&self, id: usize) -> Option<ProductionRow> {
        if let Some(rows) = &self.plain {
            return rows
                .binary_search_by_key(&id, |row| row.id)
                .ok()
                .map(|i| rows[i]);
        }
        let page = self.pages.get(id / WIDTH)?;
        page.models.at(id % WIDTH, self.now - page.at)
    }

    /// 按稳定机器编号展开全部计数，调用方可复用输出空间。
    pub fn materialize(&self, pool: &impl PageExecutor, rows: &mut Vec<ProductionRow>) {
        if let Some(plain) = &self.plain {
            rows.clone_from(plain);
        } else if let Some(last) = self.pages.last() {
            rows.resize(
                last.index * WIDTH + last.models.len(),
                last.models.at(0, 0).unwrap(),
            );
            pool.for_each(rows, WIDTH, |offset, chunk| {
                let page = &self.pages[offset / WIDTH];
                let dt = self.now - page.at;
                match &page.models {
                    Models::Ready(models) => {
                        for (out, model) in chunk.iter_mut().zip(models) {
                            *out = model.at(dt);
                        }
                    }
                    Models::Deferred(snapshot) => snapshot.write(dt, chunk),
                }
            });
        } else {
            rows.clear();
        }
    }
}

impl Models {
    #[inline]
    fn at(&self, i: usize, dt: u64) -> Option<ProductionRow> {
        match self {
            Self::Ready(rows) => Some(rows.get(i)?.at(dt)),
            Self::Deferred(snapshot) => snapshot.at(i, dt),
        }
    }
}
