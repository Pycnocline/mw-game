//! 额外维度的存档视图与区块来源：同一个存储、同一把锁、同一份清单，读写落在维度命名空间。

use super::{Saving, Source};
use mw_save::{ChunkStore, SaveError};
use mw_world::{Chunk, ChunkPos, ChunkSource};
use mw_worldgen::WorldGen;
use std::sync::Arc;

/// 额外维度的区块来源：先读存档里该维度改过的区块，没有就交给该维度自己的生成器。
struct DimSource {
    gen: WorldGen,
    source: Arc<Source>,
    slug: String,
}

impl ChunkSource for DimSource {
    fn generate(&self, pos: ChunkPos) -> Chunk {
        let saved = self
            .source
            .with_store(|s| s.in_dimension(&self.slug, |s| s.get(pos)));
        match saved {
            Ok(Some(chunk)) => chunk,
            _ => self.gen.generate(pos),
        }
    }
}

impl Saving {
    /// 额外维度（`FileSlug`）的存档视图，不持锁；主存档对象释放前它必须先释放。
    pub(crate) fn scoped(&self, slug: &str) -> Saving {
        Saving {
            source: self.source.clone(),
            since: 0.,
            reported_problems: 0,
            pending: Vec::new(),
            dir: self.dir.clone(),
            retry_snapshot: false,
            _lock: None,
            scope: Some(slug.to_owned()),
        }
    }

    /// 额外维度的区块来源。
    pub(crate) fn dimension_source(
        &self,
        gen: WorldGen,
        slug: &str,
    ) -> Arc<dyn ChunkSource + Send + Sync> {
        Arc::new(DimSource {
            gen,
            source: self.source.clone(),
            slug: slug.to_owned(),
        })
    }

    /// 存档布局能否容纳额外维度（只有代文件布局可以）。
    pub(crate) fn supports_dimensions(&self) -> bool {
        self.with_store(|s| s.is_generational())
    }

    /// 在清单里声明额外维度，随下一代提交。
    pub(crate) fn declare_dimension(&self, slug: &str) -> Result<(), String> {
        self.source
            .with_store(|s| s.declare_dimension(slug))
            .map_err(|e| e.to_string())
    }

    /// 同 [`Self::evicted`]，被卸载的区块属于 `slug` 维度（`None` 是主维度）。
    pub(crate) fn evicted_in(
        &self,
        slug: Option<&str>,
        list: Vec<(ChunkPos, Chunk)>,
    ) -> Result<(), SaveError> {
        let Some(slug) = slug else {
            return self.evicted(list);
        };
        if list.is_empty() {
            return Ok(());
        }
        self.source.with_store(|s| {
            s.in_dimension(slug, |s| list.iter().for_each(|(p, c)| s.put(*p, c)));
            if self.retry_snapshot {
                return Ok(());
            }
            s.flush()
        })
    }
}
